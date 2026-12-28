//! Animation curves, hold/orb motion and rounded-rect maths (split from model.rs in 2.10.42; behaviour unchanged).

use super::*;

/// speed in arc length, so the dot glides around corners.
/// Returns (x, y) relative to the rect's top-left; `d` wraps.
pub fn rounded_rect_border_point(w: f32, h: f32, r: f32, d: f32) -> (f32, f32) {
    let r = r.clamp(0.0, (w.min(h) / 2.0).max(0.0));
    let straight_x = (w - 2.0 * r).max(0.0);
    let straight_y = (h - 2.0 * r).max(0.0);
    let arc = std::f32::consts::FRAC_PI_2 * r;
    let per = 2.0 * (straight_x + straight_y) + 4.0 * arc;
    if per <= 0.0 {
        return (0.0, 0.0);
    }
    let mut d = d.rem_euclid(per);
    // Top straight, left -> right.
    if d < straight_x {
        return (r + d, 0.0);
    }
    d -= straight_x;
    // Top-right arc, centre (w-r, r), angle -90..0 deg.
    if d < arc {
        let a = -std::f32::consts::FRAC_PI_2 + d / r.max(0.001);
        return (w - r + r * a.cos(), r + r * a.sin());
    }
    d -= arc;
    // Right straight, top -> bottom.
    if d < straight_y {
        return (w, r + d);
    }
    d -= straight_y;
    // Bottom-right arc, centre (w-r, h-r), angle 0..90 deg.
    if d < arc {
        let a = d / r.max(0.001);
        return (w - r + r * a.cos(), h - r + r * a.sin());
    }
    d -= arc;
    // Bottom straight, right -> left.
    if d < straight_x {
        return (w - r - d, h);
    }
    d -= straight_x;
    // Bottom-left arc, centre (r, h-r), angle 90..180 deg.
    if d < arc {
        let a = std::f32::consts::FRAC_PI_2 + d / r.max(0.001);
        return (r + r * a.cos(), h - r + r * a.sin());
    }
    d -= arc;
    // Left straight, bottom -> top.
    if d < straight_y {
        return (0.0, h - r - d);
    }
    d -= straight_y;
    // Top-left arc, centre (r, r), angle 180..270 deg.
    let a = std::f32::consts::PI + d / r.max(0.001);
    (r + r * a.cos(), r + r * a.sin())
}

/// Perimeter of a rounded rect border (2.9.38), companion to
/// `rounded_rect_border_point`.
pub fn rounded_rect_perimeter(w: f32, h: f32, r: f32) -> f32 {
    let r = r.clamp(0.0, (w.min(h) / 2.0).max(0.0));
    2.0 * ((w - 2.0 * r).max(0.0) + (h - 2.0 * r).max(0.0))
        + 2.0 * std::f32::consts::PI * r
}

/// Ease-out cubic for the mini/max window shrink-grow animation
/// (2.9.23): fast start, soft landing on the toggle.
/// Smoothstep 0..1 (2.9.48): soft alpha falloff for glow/wave.
/// Hold durations (2.9.48 fork audit): one definition for
/// every hold-to-change surface.
pub const HOLD_TOGGLE_SECS: f32 = 0.4;
pub const HOLD_CONFIRM_SECS_F: f32 = 0.8;

/// Linear hold progress 0..1 (old animation, all surfaces).
pub fn hold_frac(elapsed_secs: f32, total_secs: f32) -> f32 {
    if total_secs <= 0.0 { return 1.0; }
    (elapsed_secs / total_secs).clamp(0.0, 1.0)
}

pub fn smoothstep(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

pub fn ease_out_cubic(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    1.0 - (1.0 - t).powi(3)
}

/// Interpolate a window rect (x, y, w, h) for the shrink-grow
/// animation (2.9.23).
pub fn lerp_rect(
    from: (f32, f32, f32, f32),
    to: (f32, f32, f32, f32),
    t: f32,
) -> (f32, f32, f32, f32) {
    let t = ease_out_cubic(t);
    (
        from.0 + (to.0 - from.0) * t,
        from.1 + (to.1 - from.1) * t,
        from.2 + (to.2 - from.2) * t,
        from.3 + (to.3 - from.3) * t,
    )
}

pub fn clamp_window(x: f32, y: f32, w: f32, h: f32) -> (f32, f32, f32, f32) {
    (
        x.clamp(-200.0, 10000.0),
        y.clamp(0.0, 6000.0),
        w.clamp(MIN_WINDOW_W, 7680.0),
        h.clamp(MIN_WINDOW_H, 4320.0),
    )
}

/// Which secondary List/picker columns fit at a given row width
/// (2.8.1): price and window % always get their own fixed-width
/// right-aligned columns; source/funding/volume/sparkline drop
/// out in that order as the row narrows, so text never overlaps.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ListColumns {
    pub sparkline: bool,
    pub volume: bool,
    pub funding: bool,
    pub source: bool,
}

pub fn list_columns(width: f32) -> ListColumns {
    ListColumns {
        sparkline: width >= 600.0,
        volume: width >= 660.0,
        funding: width >= 800.0,
        source: width >= 900.0,
    }
}

/// List rank-move column (2.10.38, Yip: "頭48 排名變動顯示
/// 在list上面"): the Top-48 24h-volume rank change vs ~1m
/// ago, shown beside the rank on the List page. Same source
/// as the ticker tape / hover card signal (ticker_signals,
/// meta snapshots ~55-90s apart, zero extra fetch); the
/// rank printed on List rows is the same combined ranking,
/// so the delta always matches the # beside it. Only the
/// current Top 48 carries a value: a coin that just climbed
/// in has no ~1m-ago Top-48 baseline (NoBaseline, "—"), a
/// coin that dropped out (rank > 48) shows nothing rather
/// than a stale move, and an unchanged rank is Flat ("--",

/// linear to exactly 0 at 0.88, 0 after -- the last
/// visible frame is already clean, nothing lingers.
pub fn firework_fade(frac: f32) -> f32 {
    let f = frac.clamp(0.0, 1.0);
    if f >= 0.88 {
        0.0
    } else if f < 0.62 {
        1.0
    } else {
        1.0 - (f - 0.62) / 0.26
    }
}

/// Version-button FX clearing (2.10.28, Yip: residual
/// glow after checking completes / hold released).
/// A clean repaint is owed whenever an effect turns
/// OFF (checking -> done, hold -> released, firework
/// -> cleared): the frame that last drew the effect
/// must never be the last presented frame.
pub fn fx_clear_repaint_needed(
    prev_checking: bool,
    now_checking: bool,
    prev_hold: bool,
    now_hold: bool,
    prev_firework: bool,
    now_firework: bool,
) -> bool {
    (prev_checking && !now_checking)
        || (prev_hold && !now_hold)
        || (prev_firework && !now_firework)
}

/// Sidebar wheel page step (2.9.17): same page order as Tab

/// so accelerating never makes anything jump position.
pub const ORB_BASE_ROT_SPEED: f32 = 0.45; // rad/s, 2.10.23 constant
pub const ORB_SPEED_FACTOR_MIN: f32 = 0.4; // calm
pub const ORB_SPEED_FACTOR_MAX: f32 = 1.6; // agitated
pub const BEAM_LAPS_PER_SEC_MIN: f32 = 0.30; // calm: one lap ~3.3s
pub const BEAM_LAPS_PER_SEC_MAX: f32 = 1.25; // agitated: one lap 0.8s

/// Slow-to-fast agitation 0..=1 at `elapsed_secs` into a
/// check whose minimum duration is `duration_secs`:
/// smoothstep progress -- monotonic, 0 at the start,
/// 1 at (and after) the duration. No randomness: every
/// check accelerates the same way (2.10.30).
pub fn orb_agitation(elapsed_secs: f32, duration_secs: f32) -> f32 {
    if duration_secs <= 0.0 {
        return 1.0;
    }
    smoothstep(elapsed_secs.max(0.0) / duration_secs)
}

/// Orb rotation speed (rad/s) for an agitation level:
/// monotonic in agitation, slow band 0.18..=0.72 rad/s.
pub fn orb_rot_speed(agitation: f32) -> f32 {
    let a = agitation.clamp(0.0, 1.0);
    ORB_BASE_ROT_SPEED
        * (ORB_SPEED_FACTOR_MIN + (ORB_SPEED_FACTOR_MAX - ORB_SPEED_FACTOR_MIN) * a)
}

/// Checking-wave travel speed (rad/s) for the same
/// agitation value: 0.9 calm .. 2.3 agitated.
pub fn orb_wave_speed(agitation: f32) -> f32 {
    0.9 + 1.4 * agitation.clamp(0.0, 1.0)
}

/// Flowing border-beam speed (laps/s) for the same
/// agitation value: 0.30 calm .. 1.25 agitated, so the
/// beam visibly gathers pace over the check and laps
/// the button several times (2.10.30).
pub fn beam_laps_per_sec(agitation: f32) -> f32 {
    BEAM_LAPS_PER_SEC_MIN
        + (BEAM_LAPS_PER_SEC_MAX - BEAM_LAPS_PER_SEC_MIN) * agitation.clamp(0.0, 1.0)
}

/// Beam tail length as a fraction of the frame perimeter:
/// short and faint while calm, stretching as it speeds
/// up (the "variation" is in the tail/brightness, the
/// speed itself only ever rises).
pub fn beam_tail_len(agitation: f32) -> f32 {
    0.18 + 0.22 * agitation.clamp(0.0, 1.0)
}

/// Stateful checking-orb motion for one check. Advance
/// once per frame with the frame dt; phases integrate
/// the instantaneous speeds, agitation follows the
/// slow-to-fast ramp over `duration` seconds.
#[derive(Clone, Copy, Debug)]
pub struct OrbMotion {
    pub duration: f32,
    pub elapsed: f32,
    pub agitation: f32,
    /// Integrated rotation phase (rad).
    pub phase: f32,
    /// Integrated wave phase (rad).
    pub wave_phase: f32,
    /// Integrated beam position (laps, fractional part
    /// is the head position around the frame).
    pub beam_laps: f32,
}

impl OrbMotion {
    pub fn new(duration_secs: f32) -> Self {
        Self {
            duration: duration_secs.max(0.1),
            elapsed: 0.0,
            agitation: 0.0,
            phase: 0.0,
            wave_phase: 0.0,
            beam_laps: 0.0,
        }
    }

    /// Advance by `dt` seconds (clamped to one slow frame
    /// so a stall never teleports the orb). Midpoint
    /// agitation keeps the integral accurate at any fps.
    pub fn advance(&mut self, dt: f32) {
        let dt = dt.clamp(0.0, 0.1);
        if dt <= 0.0 {
            return;
        }
        let mid = orb_agitation(self.elapsed + dt * 0.5, self.duration);
        self.phase += orb_rot_speed(mid) * dt;
        self.wave_phase += orb_wave_speed(mid) * dt;
        self.beam_laps += beam_laps_per_sec(mid) * dt;
        self.elapsed += dt;
        self.agitation = orb_agitation(self.elapsed, self.duration);
    }
}

/// Tooltip layering (2.10.30, Yip photo: the coin
/// button tooltip drew over the open coin picker's
/// title). egui tooltips live on Order::Tooltip, above
/// every Foreground floating layer, so an underlying
/// control's tooltip always pierces a picker / dropdown
/// / popup. Correct UX: while any floating layer is
/// open, underlying tooltips are suppressed entirely
/// (the layer is the focus; the tooltip would only
/// cover its title/data). The top layer's OWN tooltips


#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::*;

    #[test]
    fn orb_agitation_slow_to_fast_ramp() {
        // 2.10.30: agitation is a monotonic slow-to-fast
        // ramp over the check duration (calm 0 at the
        // start, full 1 at/after the duration), identical
        // every check -- no random wandering (2.10.25
        // behaviour replaced at Yip's request).
        for dur in [3.0f32, 4.0, 5.0] {
            assert_eq!(orb_agitation(0.0, dur), 0.0);
            assert_eq!(orb_agitation(dur, dur), 1.0);
            assert_eq!(orb_agitation(dur + 2.0, dur), 1.0, "long check stays full");
            let mut prev = 0.0f32;
            for i in 0..=240 {
                let a = orb_agitation(i as f32 / 60.0, dur);
                assert!((0.0..=1.0).contains(&a), "dur {dur} a {a}");
                assert!(a >= prev, "dur {dur} went backwards {prev} -> {a}");
                assert!((a - prev).abs() < 0.03, "dur {dur} jump {prev} -> {a}");
                prev = a;
            }
            // Slow start: first quarter of the check is
            // still calm; last quarter is near full speed.
            assert!(orb_agitation(dur * 0.25, dur) < 0.2);
            assert!(orb_agitation(dur * 0.75, dur) > 0.8);
        }
        assert_eq!(orb_agitation(1.0, 0.0), 1.0, "zero duration = full");
    }
    #[test]
    fn orb_speed_synced_to_agitation() {
        // Rotation speed monotonic in agitation, slow band
        // 0.4x..1.6x of the 2.10.23 constant 0.45 rad/s.
        assert!((orb_rot_speed(0.0) - 0.18).abs() < 1e-6);
        assert!((orb_rot_speed(1.0) - 0.72).abs() < 1e-6);
        assert!(orb_rot_speed(0.0) < orb_rot_speed(0.5));
        assert!(orb_rot_speed(0.5) < orb_rot_speed(1.0));
        // Out-of-range agitation clamps, never frantic.
        assert_eq!(orb_rot_speed(-1.0), orb_rot_speed(0.0));
        assert_eq!(orb_rot_speed(2.0), orb_rot_speed(1.0));
        // Wave + beam follow the same agitation value.
        assert!(orb_wave_speed(0.0) < orb_wave_speed(1.0));
        assert!((beam_laps_per_sec(0.0) - 0.30).abs() < 1e-6);
        assert!((beam_laps_per_sec(1.0) - 1.25).abs() < 1e-6);
        assert!(beam_laps_per_sec(0.0) < beam_laps_per_sec(0.5));
        assert!(beam_laps_per_sec(0.5) < beam_laps_per_sec(1.0));
        assert_eq!(beam_laps_per_sec(-1.0), beam_laps_per_sec(0.0));
        assert_eq!(beam_laps_per_sec(2.0), beam_laps_per_sec(1.0));
        // Tail stretches as it accelerates (variation).
        assert!(beam_tail_len(0.0) < beam_tail_len(1.0));
        assert!((beam_tail_len(1.0) - 0.40).abs() < 1e-6);
    }
    #[test]
    fn orb_phase_integrates_without_jumps() {
        // Phases integrate instantaneous speed: every frame
        // step is bounded by max speed * dt, phases only
        // move forward, instantaneous speed rises over the
        // check (slow -> fast), and 30fps vs 60fps
        // partitions land on (nearly) the same phases.
        let run = |dt: f32| {
            let mut m = OrbMotion::new(4.0);
            let (mut pp, mut pw, mut pb) = (m.phase, m.wave_phase, m.beam_laps);
            let mut first_step = None;
            let mut last_step = 0.0f32;
            let steps = (4.0 / dt).round() as usize;
            for _ in 0..steps {
                m.advance(dt);
                let step = m.phase - pp;
                assert!(step >= 0.0 && step <= orb_rot_speed(1.0) * dt + 1e-6,
                    "phase step {step} dt {dt}");
                let wstep = m.wave_phase - pw;
                assert!(wstep >= 0.0 && wstep <= orb_wave_speed(1.0) * dt + 1e-6);
                let bstep = m.beam_laps - pb;
                assert!(bstep >= 0.0 && bstep <= beam_laps_per_sec(1.0) * dt + 1e-6,
                    "beam step {bstep} dt {dt}");
                if first_step.is_none() { first_step = Some(bstep); }
                last_step = bstep;
                pp = m.phase; pw = m.wave_phase; pb = m.beam_laps;
            }
            // Beam really accelerates: last frame covers
            // several times the first frame's laps.
            assert!(last_step > first_step.unwrap() * 2.5,
                "beam did not gather pace: {} -> {last_step}", first_step.unwrap());
            m
        };
        let m60 = run(1.0 / 60.0);
        let m30 = run(1.0 / 30.0);
        assert!((m60.phase - m30.phase).abs() < 0.01);
        assert!((m60.wave_phase - m30.wave_phase).abs() < 0.02);
        assert!((m60.beam_laps - m30.beam_laps).abs() < 0.01);
        // Several laps over a 4s check, agitation full.
        assert!(m60.beam_laps > 2.5 && m60.beam_laps < 4.0,
            "laps {}", m60.beam_laps);
        assert_eq!(m60.agitation, 1.0);
        // Shortest (3s) and longest (5s) checks also lap
        // several times.
        for dur in [3.0f32, 5.0] {
            let mut m = OrbMotion::new(dur);
            for _ in 0..(dur * 60.0) as usize { m.advance(1.0 / 60.0); }
            assert!(m.beam_laps > 2.0 && m.beam_laps < 4.5,
                "dur {dur} laps {}", m.beam_laps);
        }
        // A stall dt is clamped: no teleport after a hang.
        let mut m = OrbMotion::new(4.0);
        m.advance(5.0);
        assert!(m.phase <= orb_rot_speed(1.0) * 0.1 + 1e-6);
        assert!(m.elapsed <= 0.1 + 1e-6);
    }

}
