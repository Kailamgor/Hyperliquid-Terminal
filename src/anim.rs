//! Unified animation language (2.9.48).
//!
//! Patterns adapted from open-source references (see NOTICE.md):
//! Libraries.dev (Jakub Antalik, MIT) Border beam + Thinking
//! orbs (2.10.15) — travelling border glow with bloom layers
//! and pulse-inner breathing; dotted-orb state indicator
//! (searching scan meridian). Since 2.10.62 the orb lives
//! on the Grid Ripple event block -- 2.10.63 riding its
//! top frame line, five states -- never on version
//! Checking or any hold button. React/npm originals
//! cannot run in egui, so the patterns are re-implemented
//! here; no code copied.
//! egui_animate / egui_animation (MIT OR Apache-2.0) — normalized
//! 0..1 progress driving a scoped painter; ConfettiKit (MIT) —
//! rectangle-perimeter emitter, seeded deterministic particles,
//! closed-form gravity/drag/fade. No code copied; egui painter
//! implementation written for this app because egui_animate only
//! transitions Ui state (no particles/hold/glow) and ConfettiKit
//! is SwiftUI.
//!
//! Hold language (2.10.62): press in, grow agitated, release
//! with a pop -- no progress fill, width never encodes hold
//! progress. Accent only as signal, soft multi-layer falloff
//! instead of hard bands, fireworks bursting from the frame.

use crate::theme::Palette;
use egui::{Color32, Pos2, Rect, Stroke, StrokeKind, Vec2};
use hyperliquid_terminal::model::{
    beam_tail_len, ease_out_cubic, firework_fade, hold_agitation, hold_jitter,
    hold_press_depth, hold_release_pulse, ripple_cell_intensity, ripple_tier_peak,
    ripple_tier_spec, CheckingMotion, OrbState, RippleTier,
};

fn rgba(c: Color32, a: f32) -> Color32 {
    Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), a.clamp(0.0, 255.0) as u8)
}

/// Hold surface (2.10.62, Yip: "唔要進度條、壓下、
/// 釋放、躁動" -- replaces the 2.9.48 sweep + 2.10.16
/// charge front/sparks/arc): NO progress fill; width
/// never encodes hold progress. While held the button
/// presses in -- darker face, inset top shadow, bottom
/// lip light, frame held accent -- and grows agitated
/// toward the fire point: micro-jitter capped at 1px
/// (surface only; caller text never moves) plus frame
/// breathing that quickens and brightens. On release
/// (`release` = (t 0..1 over HOLD_RELEASE_SECS, hold
/// fraction at release)) it springs back with one
/// pulse; a fired release (from_frac >= 1) pops with a
/// stronger accent glow, an early release just springs
/// back plainly. Fire timing and once-per-hold logic
/// stay with the callers, untouched.
pub fn hold_surface(
    painter: &egui::Painter,
    rect: Rect,
    frac: f32,
    release: Option<(f32, f32)>,
    accent_border: bool,
    pal: &Palette,
) {
    let a = pal.accent;
    let f = frac.clamp(0.0, 1.0);
    let (depth, pulse, fired) = match release {
        Some((t, from_frac)) => {
            let t = t.clamp(0.0, 1.0);
            (
                hold_press_depth(from_frac) * (1.0 - ease_out_cubic(t)),
                hold_release_pulse(t),
                from_frac >= 1.0,
            )
        }
        None => (hold_press_depth(f), 0.0, false),
    };
    let ag = if release.is_some() { 0.0 } else { hold_agitation(f) };
    let (jx, jy) = if release.is_some() { (0.0, 0.0) } else { hold_jitter(f) };
    // Release pop lifts the surface a touch; press
    // settles it down. Both stay inside the caller's
    // rect neighbourhood and never move the text.
    let lift = -1.5 * pulse + 0.5 * depth;
    let surf = rect.translate(Vec2::new(jx, jy + lift));
    // Release glow behind the frame (fired = full
    // accent halo, early release = faint breath).
    if pulse > 0.01 {
        let glow = if fired { 110.0 } else { 40.0 } * pulse;
        painter.rect_stroke(
            surf.expand(2.0 * pulse),
            8.0 + 2.0 * pulse,
            Stroke::new(2.0_f32, rgba(a, glow)),
            StrokeKind::Outside,
        );
    }
    painter.rect_filled(surf, 8.0, pal.raised_bg);
    painter.rect_filled(surf, 8.0, rgba(a, if accent_border { 26.0 } else { 14.0 }));
    if depth > 0.01 {
        // Pressed face: darker overall, deepening with
        // agitation; inset shadow along the top/left,
        // a catching light on the bottom lip.
        painter.rect_filled(
            surf,
            8.0,
            Color32::from_rgba_unmultiplied(4, 8, 12, (30.0 * depth + 20.0 * ag) as u8),
        );
        let inner = surf.shrink(1.0);
        let p = painter.with_clip_rect(inner);
        for (h, alpha) in [(5.0_f32, 26.0_f32), (3.0, 44.0), (1.5, 70.0)] {
            p.rect_filled(
                Rect::from_min_size(inner.min, Vec2::new(inner.width(), h)),
                7.0,
                Color32::from_rgba_unmultiplied(0, 0, 0, (alpha * depth) as u8),
            );
            p.rect_filled(
                Rect::from_min_size(inner.min, Vec2::new(h * 0.7, inner.height())),
                7.0,
                Color32::from_rgba_unmultiplied(0, 0, 0, (alpha * 0.6 * depth) as u8),
            );
        }
        let lip = if pal.dark {
            Color32::from_rgba_unmultiplied(255, 255, 255, (42.0 * depth) as u8)
        } else {
            Color32::from_rgba_unmultiplied(255, 255, 255, (90.0 * depth) as u8)
        };
        p.line_segment(
            [
                Pos2::new(inner.left() + 8.0, inner.bottom() - 1.0),
                Pos2::new(inner.right() - 8.0, inner.bottom() - 1.0),
            ],
            Stroke::new(1.0_f32, lip),
        );
    }
    // Frame: accent while pressed / accent_border;
    // breathing quickens + brightens with agitation.
    let breathe = 0.5 + 0.5 * (f * f * 60.0).sin();
    let holding = depth > 0.01 || f > 0.0;
    painter.rect_stroke(
        surf,
        8.0,
        Stroke::new(
            if accent_border || holding {
                1.5_f32 + 0.6 * ag * breathe + 0.5 * pulse
            } else {
                1.0_f32
            },
            if accent_border || holding {
                rgba(a, 215.0 + 40.0 * ag * breathe)
            } else {
                pal.border
            },
        ),
        StrokeKind::Inside,
    );
}

/// Dock showing-cell surface: the 10s carousel progress
/// is time truth (width linear in elapsed time, full =
/// next coin), so it keeps the left-to-right sweep the
/// hold buttons dropped in 2.10.62. Split out of the
/// old hold_surface so the two languages never blur:
/// showing = progress, hold = press/agitate/release.
pub fn showing_surface(painter: &egui::Painter, rect: Rect, frac: f32, pal: &Palette) {
    painter.rect_filled(rect, 8.0, pal.raised_bg);
    painter.rect_filled(rect, 8.0, rgba(pal.accent, 26.0));
    let f = frac.clamp(0.0, 1.0);
    if f > 0.0 {
        let inner = rect.shrink(1.0);
        let mut fill = inner;
        fill.set_width(inner.width() * f);
        painter.rect_filled(fill, 7.0, Color32::from_rgba_unmultiplied(4, 8, 12, 118));
        for (w, alpha) in [(9.0_f32, 34.0_f32), (5.0, 58.0), (2.0, 92.0)] {
            let x = fill.right() - w / 2.0;
            if x > inner.left() + 2.0 {
                painter.line_segment(
                    [Pos2::new(x, inner.top() + 3.0), Pos2::new(x, inner.bottom() - 3.0)],
                    Stroke::new(w, Color32::from_rgba_unmultiplied(4, 8, 12, alpha as u8)),
                );
            }
        }
    }
    painter.rect_stroke(
        rect,
        8.0,
        Stroke::new(1.5_f32, pal.accent),
        StrokeKind::Inside,
    );
}

/// Checking wave (2.10.30 slow-to-fast ramp; orb
/// removed 2.10.62 -- it lives on the ripple event
/// card now): `motion.agitation` (monotonic smoothstep
/// ramp over the check, model::CheckingMotion) drives
/// the wave amplitude / spatial frequency / travel
/// speed and the flowing border beam, so the pill
/// reads as one synchronised state gathering pace.
/// Beam rides the frame edge, never covers the label.
pub fn checking_wave(painter: &egui::Painter, rect: Rect, motion: &CheckingMotion, pal: &Palette) {
    let p = painter.with_clip_rect(rect.shrink(1.0));
    let a = pal.accent;
    let ag = motion.agitation.clamp(0.0, 1.0);
    // Wave follows the same agitation: calm = shallow,
    // long, faint swell; agitated = taller, tighter,
    // brighter. Phase is integrated (motion.wave_phase),
    // so travel speed changes never jump the wave.
    let amp_scale = 0.55 + 0.9 * ag;
    let spatial = 2.6 + 1.8 * ag;
    let alpha_scale = 0.7 + 0.6 * ag;
    let waves = [
        (2.6_f32, 16.0_f32, 5.0_f32, 0.0_f32),
        (1.6, 44.0, 1.4, 0.9),
    ];
    for (amp, alpha, width, lag) in waves {
        let steps = 64;
        let mut prev: Option<Pos2> = None;
        for i in 0..=steps {
            let u = i as f32 / steps as f32;
            let env = (u * std::f32::consts::PI).sin(); // calm at both edges
            let y = rect.center().y
                + amp * amp_scale * env
                    * (motion.wave_phase - lag + u * spatial).sin();
            let pos = Pos2::new(rect.left() + 4.0 + u * (rect.width() - 8.0), y);
            if let Some(pr) = prev {
                p.line_segment([pr, pos],
                    Stroke::new(width, rgba(a, alpha * alpha_scale)));
            }
            prev = Some(pos);
        }
    }
    // No orb here since 2.10.62 (Yip: orb moves to the
    // ripple event card): Checking is text + wave +
    // flowing beam only.
    // Flowing border beam (2.10.30, Yip: the light ring
    // laps several times, slow -> fast, with variation):
    // head position is the integrated beam_laps (speed
    // 0.30 -> 1.25 laps/s on the same ramp), tail
    // stretches and brightens as it accelerates. It
    // replaces the old border-breathing stroke -- one
    // beam on the frame edge, label text untouched.
    checking_beam(painter, rect, motion, a);
}

/// Checking flowing beam: border_beam_color geometry
/// (arc-length rounded perimeter, radius 8, bloom
/// layers) with ramp-driven head/tail/brightness.
fn checking_beam(painter: &egui::Painter, rect: Rect, motion: &CheckingMotion, color: Color32) {
    let ag = motion.agitation.clamp(0.0, 1.0);
    let frame = rect.shrink(0.75);
    let radius = 8.0 - 0.75;
    // Faint base frame, brightening with the ramp.
    painter.rect_stroke(
        frame,
        radius,
        Stroke::new(1.0_f32, rgba(color, 30.0 + 45.0 * ag)),
        StrokeKind::Inside,
    );
    let head = motion.beam_laps.rem_euclid(1.0);
    let tail_len = beam_tail_len(ag);
    let bright = 0.55 + 0.45 * ag;
    let steps = 44;
    let mut prev: Option<Pos2> = None;
    for i in 0..=steps {
        let f = 1.0 - i as f32 / steps as f32; // 1 at head
        let u = head - tail_len * (i as f32 / steps as f32);
        let pos = rounded_perimeter_point(frame, radius, u);
        if let Some(pr) = prev {
            let g = f * f * (3.0 - 2.0 * f);
            painter.line_segment([pr, pos],
                Stroke::new(1.5 + 3.6 * g, rgba(color, 26.0 * g * bright)));
            painter.line_segment([pr, pos],
                Stroke::new(0.8 + 1.9 * g, rgba(color, 150.0 * g * bright)));
            painter.line_segment([pr, pos],
                Stroke::new(0.5 + 0.9 * g,
                    rgba(blend(color, Color32::WHITE, 0.55), 215.0 * g * g * bright)));
        }
        prev = Some(pos);
    }
    // Head glow grows as it gathers pace.
    let hp = rounded_perimeter_point(frame, radius, head);
    let hs = 0.75 + 0.45 * ag;
    painter.circle_filled(hp, 5.2 * hs, rgba(color, 42.0 * bright));
    painter.circle_filled(hp, 3.0 * hs, rgba(color, 120.0 * bright));
    painter.circle_filled(hp, 1.7 * hs,
        rgba(blend(color, Color32::WHITE, 0.7), 245.0 * bright));
}

/// Deterministic pseudo-random in 0..1 from a seed (ConfettiKit
/// pattern: seeded simulation, same burst every replay).
fn seed_rand(seed: u32) -> f32 {
    let mut x = seed.wrapping_mul(2654435761);
    x ^= x >> 15;
    x = x.wrapping_mul(2246822519);
    x ^= x >> 13;
    (x % 10000) as f32 / 10000.0
}

/// Point + outward normal at perimeter fraction u of a rect.
fn perimeter_point(rect: Rect, u: f32) -> (Pos2, Vec2) {
    let w = rect.width();
    let h = rect.height();
    let per = 2.0 * (w + h);
    let mut d = u.fract() * per;
    if d < w {
        return (Pos2::new(rect.left() + d, rect.top()), Vec2::new(0.0, -1.0));
    }
    d -= w;
    if d < h {
        return (Pos2::new(rect.right(), rect.top() + d), Vec2::new(1.0, 0.0));
    }
    d -= h;
    if d < w {
        return (Pos2::new(rect.right() - d, rect.bottom()), Vec2::new(0.0, 1.0));
    }
    d -= w;
    (Pos2::new(rect.left(), rect.bottom() - d), Vec2::new(-1.0, 0.0))
}

/// Party popper (2.10.23, Yip: fireworks become a party
/// popper, rough contrast; tail stuck on the button in
/// his photo). Chunky paper confetti + streamers burst
/// OUTWARD from the button frame: thick high-contrast
/// rectangles and curled ribbons, seeded/deterministic,
/// gravity fall, spin. Root-cause fixes for the stuck
/// tail: (1) no long trails drawn back to the frame --
/// pieces start outside the frame and only travel away,
/// so nothing crosses or lingers on the button face;
/// (2) alpha is fully zero by frac 0.88 (hard end, the
/// caller clears state at 1.0 and repaints once more),
/// so the last visible frame is already clean;
/// (3) one burst, no staggered late waves restarting
/// near the end. Effects fork by mode (2.10.23): dark =
/// neon-bright pieces with a soft glow, light = matte
/// Morandi-deep pieces, no glow, white pieces outlined
/// by contrast against the tile. Same callers as the old
/// border firework (checking done, settings restore);
/// mode buttons still get none.
pub fn border_firework(painter: &egui::Painter, rect: Rect, frac: f32, pal: &Palette) {
    let f = frac.clamp(0.0, 1.0);
    if f >= 0.88 { return; } // hard clean end
    let fade = firework_fade(f); // exactly 0 by 0.88 (model, tested)
    let colors: [Color32; 6] = if pal.dark {
        [
            pal.accent,
            Color32::from_rgb(0, 230, 170),   // HK neon green
            Color32::from_rgb(255, 70, 130),  // neon pink
            Color32::from_rgb(255, 200, 40),  // neon amber
            Color32::from_rgb(80, 200, 255),  // neon cyan
            Color32::WHITE,
        ]
    } else {
        [
            pal.accent,
            Color32::from_rgb(122, 148, 116), // Morandi sage
            Color32::from_rgb(178, 116, 108), // Morandi clay
            Color32::from_rgb(196, 162, 92),  // Morandi ochre
            Color32::from_rgb(104, 124, 152), // Morandi slate blue
            Color32::from_rgb(70, 64, 58),    // rough dark contrast
        ]
    };
    let count = 46u32;
    for i in 0..count {
        let seed = 7000 + i * 31;
        let u = (i as f32 + seed_rand(seed + 1) * 0.9) / count as f32;
        let (origin, normal) = perimeter_point(rect, u);
        let tangent = Vec2::new(-normal.y, normal.x);
        // Start just outside the frame, travel only outward.
        let start = origin + normal * 3.0;
        let speed = 36.0 + 50.0 * seed_rand(seed + 5);
        let drift = (seed_rand(seed + 3) - 0.5) * 46.0;
        // Ease-out travel + gravity: pop, then paper fall.
        let travel = speed * (1.0 - (1.0 - f).powi(2));
        let pos = start
            + normal * travel
            + tangent * (drift * f)
            + Vec2::new(0.0, 58.0 * f * f);
        let alpha = 255.0 * fade;
        let c = colors[(i % 6) as usize];
        if i % 3 == 2 {
            // Streamer: short curled ribbon trailing AWAY
            // from the frame (behind the piece, never back
            // to the button), drawn as 3 chunky segments.
            let dir = (normal * 0.7 + tangent * (drift / 60.0)
                + Vec2::new(0.0, 0.55)).normalized();
            let side = Vec2::new(-dir.y, dir.x);
            let curl = 3.2 * (f * 9.0 + seed_rand(seed + 7) * 6.28).sin();
            let p1 = pos - dir * 7.0 + side * curl;
            let p2 = pos - dir * 14.0 - side * curl;
            if pal.dark {
                painter.line_segment([p2, p1], Stroke::new(5.0_f32, rgba(c, alpha * 0.22)));
            }
            painter.line_segment([p2, p1], Stroke::new(3.0_f32, rgba(c, alpha)));
            painter.line_segment([p1, pos], Stroke::new(3.0_f32, rgba(c, alpha)));
        } else {
            // Confetti: chunky spinning paper rectangle.
            let ang = seed_rand(seed + 9) * 6.28 + f * (5.0 + 6.0 * seed_rand(seed + 11));
            let (sa, ca) = ang.sin_cos();
            let hw = 3.4 + 2.2 * seed_rand(seed + 13);
            let hh = 1.7 + 1.1 * seed_rand(seed + 15);
            let corners: Vec<Pos2> = [(-hw, -hh), (hw, -hh), (hw, hh), (-hw, hh)]
                .iter()
                .map(|(x, y)| pos + Vec2::new(x * ca - y * sa, x * sa + y * ca))
                .collect();
            if pal.dark {
                painter.circle_filled(pos, hw * 1.15, rgba(c, alpha * 0.16));
            }
            painter.add(egui::Shape::convex_polygon(
                corners, rgba(c, alpha), Stroke::NONE));
        }
    }
}

/// 1m anomaly frame (2.10.23, Yip: glowing/flashing frame,
/// NOT flowing light -- replaces the travelling border
/// beam on Wall cells and ticker capsules; Dock showing
/// keeps its beam, that is a progress signal not 1m).
/// The WHOLE frame glows and flashes in the move colour;
/// no head travels around it. Effects fork by mode:
/// dark = Hong Kong neon (layered outer glow + bright
/// core, flash ~1.4Hz), light = inverse matte frame
/// (thick deep move-colour frame + white inner frame +
/// faint inverse wash, same flash, no glow -- Morandi
/// tiles stay calm). Radius 8, frame on the rect edge.
pub fn anomaly_frame(painter: &egui::Painter, rect: Rect, time: f64, color: Color32, dark: bool) {
    // Flash: smooth pulse, never fully off (still readable
    // as "this cell is the anomaly" at the trough).
    let pulse = 0.5 + 0.5 * (time * 8.8).sin() as f32; // ~1.4Hz
    let frame = rect.shrink(0.75);
    if dark {
        // Neon glow layers outside-in, then bright core.
        for (grow, width, alpha) in [
            (2.5_f32, 5.0_f32, 26.0 + 40.0 * pulse),
            (1.2, 3.2, 60.0 + 80.0 * pulse),
        ] {
            painter.rect_stroke(
                frame.expand(grow), 8.0 + grow,
                Stroke::new(width, rgba(color, alpha)),
                StrokeKind::Inside,
            );
        }
        painter.rect_stroke(
            frame, 8.0,
            Stroke::new(2.0_f32, rgba(blend(color, Color32::WHITE, 0.35 * pulse),
                190.0 + 65.0 * pulse)),
            StrokeKind::Inside,
        );
    } else {
        // Inverse: deep frame + white inner line + wash.
        painter.rect_filled(frame, 8.0, rgba(color, 16.0 + 22.0 * pulse));
        painter.rect_stroke(
            frame, 8.0,
            Stroke::new(2.6_f32, rgba(color, 170.0 + 85.0 * pulse)),
            StrokeKind::Inside,
        );
        painter.rect_stroke(
            frame.shrink(2.6), 6.0,
            Stroke::new(1.4_f32, rgba(Color32::WHITE, 150.0 + 90.0 * pulse)),
            StrokeKind::Inside,
        );
    }
}

/// Drag value label (2.10.18, Yip correction: the 2.10.17
/// drag-firework request was a typo -- dragging gets a
/// small label that follows the value, not sparks; the
/// sparkler is removed). One drawing point for every drag
/// label: a small bubble centred on the drag anchor (slider
/// knob / chart pointer), floating just above it with a
/// caret pointing back at the anchor, so the number being
/// dragged is readable at the hand instead of only in a
/// fixed pill across the control. Width is measured from
/// the text (never guessed, never truncated), the bubble
/// clamps inside `bounds` horizontally and flips below the
/// anchor when there is no room above; the caret stays on
/// the anchor x even when the bubble is clamped. Same frame
/// language as everywhere: radius 8, raised surface, accent
/// border (accent = signal: this is the live value). Drawn
/// by callers on the foreground layer / last, so it is
/// never covered by the row or chart under it; it exists
/// only while dragging and vanishes on release.
pub fn drag_label(painter: &egui::Painter, anchor: Pos2, text: &str, bounds: Rect, pal: &Palette) {
    let font = egui::FontId::proportional(12.0);
    let tw = painter.layout_no_wrap(text.to_owned(), font.clone(), pal.text).size().x;
    let w = (tw + 16.0).ceil();
    let h = 22.0;
    let gap = 14.0; // anchor to bubble edge (knob radius + air)
    let above = anchor.y - gap - h >= bounds.top() + 2.0;
    let y = if above { anchor.y - gap - h } else { anchor.y + gap };
    let x = (anchor.x - w / 2.0).clamp(
        bounds.left() + 2.0,
        (bounds.right() - w - 2.0).max(bounds.left() + 2.0),
    );
    let bubble = Rect::from_min_size(Pos2::new(x, y), Vec2::new(w, h));
    // Soft shadow, then bubble, then caret over the seam.
    soft_shadow(painter, bubble, 0.85);
    painter.rect(bubble, 8.0, pal.raised_bg,
        Stroke::new(1.0_f32, pal.accent), StrokeKind::Inside);
    let cx = anchor.x.clamp(bubble.left() + 10.0, bubble.right() - 10.0);
    let (edge_y, tip_y) = if above {
        (bubble.bottom() - 1.0, bubble.bottom() + 5.0)
    } else {
        (bubble.top() + 1.0, bubble.top() - 5.0)
    };
    painter.add(egui::Shape::convex_polygon(
        vec![
            Pos2::new(cx - 5.0, edge_y),
            Pos2::new(cx + 5.0, edge_y),
            Pos2::new(cx, tip_y),
        ],
        pal.raised_bg,
        Stroke::new(1.0_f32, pal.accent),
    ));
    // Cover the caret's base seam so bubble + caret read as one.
    painter.line_segment(
        [Pos2::new(cx - 4.0, edge_y), Pos2::new(cx + 4.0, edge_y)],
        Stroke::new(1.5_f32, pal.raised_bg),
    );
    painter.text(bubble.center(), egui::Align2::CENTER_CENTER, text, font, pal.text);
}

/// Point on a rounded-rect frame (2.10.9): arc-length
/// parametrised, corners follow the frame radius exactly
/// so the beam head never cuts across or floats off the
/// rounded border.
fn rounded_perimeter_point(rect: Rect, radius: f32, u: f32) -> Pos2 {
    let r = radius.min(rect.width() / 2.0).min(rect.height() / 2.0).max(0.0);
    let sw = (rect.width() - 2.0 * r).max(0.0);
    let sh = (rect.height() - 2.0 * r).max(0.0);
    let arc = std::f32::consts::FRAC_PI_2 * r;
    let per = 2.0 * (sw + sh) + 4.0 * arc;
    let mut d = u.rem_euclid(1.0) * per;
    if d < sw { return Pos2::new(rect.left() + r + d, rect.top()); }
    d -= sw;
    if d < arc {
        let a = -std::f32::consts::FRAC_PI_2 + d / r.max(0.001);
        return Pos2::new(rect.right() - r + r * a.cos(), rect.top() + r + r * a.sin());
    }
    d -= arc;
    if d < sh { return Pos2::new(rect.right(), rect.top() + r + d); }
    d -= sh;
    if d < arc {
        let a = d / r.max(0.001);
        return Pos2::new(rect.right() - r + r * a.cos(), rect.bottom() - r + r * a.sin());
    }
    d -= arc;
    if d < sw { return Pos2::new(rect.right() - r - d, rect.bottom()); }
    d -= sw;
    if d < arc {
        let a = std::f32::consts::FRAC_PI_2 + d / r.max(0.001);
        return Pos2::new(rect.left() + r + r * a.cos(), rect.bottom() - r + r * a.sin());
    }
    d -= arc;
    if d < sh { return Pos2::new(rect.left(), rect.bottom() - r - d); }
    d -= sh;
    let a = std::f32::consts::PI + d / r.max(0.001);
    Pos2::new(rect.left() + r + r * a.cos(), rect.top() + r + r * a.sin())
}

/// Border beam (2.10.5; 2.10.15 Libraries.dev Border beam
/// pattern): travelling glow head + fading tail around the
/// rounded frame (radius 8, arc-length parametrised so it
/// never cuts corners), drawn as three bloom layers --
/// wide soft halo, colour body, bright core -- over a
/// faint pulse-inner breathing frame. One beam per element,
/// never stacked with another effect on the same element.
/// Phase is offset by element position so several Wall
/// anomaly cells do not march in lockstep.
pub fn border_beam(painter: &egui::Painter, rect: Rect, time: f64, pal: &Palette) {
    border_beam_color(painter, rect, time, pal.accent);
}

/// Border beam in a caller colour (2.10.14 Wall 1m anomaly
/// cells glow up/down coloured; Dock showing accent).
pub fn border_beam_color(painter: &egui::Painter, rect: Rect, time: f64, color: Color32) {
    let frame = rect.shrink(0.75);
    let radius = 8.0 - 0.75;
    // Pulse-inner base: the whole frame breathes faintly so
    // the element reads as active even between head passes.
    let breathe = 0.5 + 0.5 * (time * 2.1).sin() as f32;
    painter.rect_stroke(
        frame,
        radius,
        Stroke::new(1.0_f32, rgba(color, 34.0 + 30.0 * breathe)),
        StrokeKind::Inside,
    );
    let phase_off = ((rect.min.x * 0.013 + rect.min.y * 0.029) % 1.0).abs();
    let head = ((time / 3.2) as f32 + phase_off).rem_euclid(1.0);
    let tail_len = 0.30_f32;
    let steps = if rect.width() > 200.0 { 52 } else { 40 };
    let mut prev: Option<Pos2> = None;
    for i in 0..=steps {
        let f = 1.0 - i as f32 / steps as f32; // 1 at head
        let u = head - tail_len * (i as f32 / steps as f32);
        let pos = rounded_perimeter_point(frame, radius, u);
        if let Some(pr) = prev {
            // Smoothstep falloff: soft tail, no hard band edge.
            let g = f * f * (3.0 - 2.0 * f);
            // Bloom halo, body, core (widths taper to tail).
            painter.line_segment([pr, pos],
                Stroke::new(1.5 + 3.6 * g, rgba(color, 26.0 * g)));
            painter.line_segment([pr, pos],
                Stroke::new(0.8 + 1.9 * g, rgba(color, 150.0 * g)));
            painter.line_segment([pr, pos],
                Stroke::new(0.5 + 0.9 * g, rgba(blend(color, Color32::WHITE, 0.55), 215.0 * g * g)));
        }
        prev = Some(pos);
    }
    // Head: layered glow + white-hot centre.
    let hp = rounded_perimeter_point(frame, radius, head);
    painter.circle_filled(hp, 5.2, rgba(color, 42.0));
    painter.circle_filled(hp, 3.0, rgba(color, 120.0));
    painter.circle_filled(hp, 1.7, rgba(blend(color, Color32::WHITE, 0.7), 245.0));
}

/// Thinking orb (2.10.15 Libraries.dev pattern;
/// 2.10.62 moved from version Checking to Grid Ripple,
/// 2.10.63 riding the event block's top frame line,
/// five states): dotted globe with
/// a scan meridian, the ONE orb drawing point --
/// callers pass state, never draw their own.
/// Calm = slow/dim/tight; Long/Short = direction
/// colour, brightness follows agitation (volatility);
/// Violent = spread dots, brighter, stronger scan
/// (capped inside the caller's radius); Searching =
/// dim base with a dominant sweeping meridian, the
/// honest "no event yet" state. Phase/agitation are
/// caller-supplied; pace is decorative, printed
/// numbers stay the data.
pub fn thinking_orb(
    painter: &egui::Painter,
    center: Pos2,
    radius: f32,
    phase: f32,
    agitation: f32,
    state: OrbState,
    color: Color32,
) {
    let ag = agitation.clamp(0.0, 1.0);
    // (alpha scale, spread, dot scale, scan strength,
    // base dimming)
    let (alpha_scale, spread, dot_scale, scan_strength, base) = match state {
        OrbState::Calm => (0.45, 0.92, 0.85, 0.25, 0.7),
        OrbState::Long | OrbState::Short => {
            (0.75 + 0.45 * ag, 1.0, 1.0, 0.6, 1.0)
        }
        OrbState::Violent => (1.15, 1.14, 1.25, 1.0, 1.1),
        OrbState::Searching => (0.8, 1.0, 0.9, 1.6, 0.35),
    };
    let rot = phase;
    let tilt = 0.42_f32;
    let (st, ct) = tilt.sin_cos();
    for ring in -3i32..=3 {
        let lat = ring as f32 * 0.38;
        let (sl, cl) = lat.sin_cos();
        let n = if ring == 0 { 14 } else { 11 };
        for j in 0..n {
            let lon = j as f32 / n as f32 * std::f32::consts::TAU + rot;
            let (so, co) = lon.sin_cos();
            let (x, y, z) = (cl * co, sl, cl * so);
            let y2 = y * ct - z * st;
            let z2 = y * st + z * ct;
            let depth = (z2 + 1.0) / 2.0;
            let scan = ((lon - rot * 1.3).rem_euclid(std::f32::consts::TAU)
                - std::f32::consts::PI).abs();
            let scan_g = (1.0 - scan / 0.55).clamp(0.0, 1.0);
            let alpha = (36.0 + 150.0 * depth) * base
                + 120.0 * scan_g * depth * scan_strength;
            let r = radius * (0.055 + 0.075 * depth
                + 0.05 * scan_g * scan_strength.min(1.0)
                + 0.02 * ag * depth) * dot_scale;
            let pos = Pos2::new(
                center.x + x * radius * spread,
                center.y - y2 * radius * spread,
            );
            painter.circle_filled(
                pos,
                r.max(0.55),
                rgba(color, alpha * alpha_scale),
            );
        }
    }
}

/// Dashed straight line (2.10.5 Wall crosshair): even dashes,
/// pixel-snapped ends, no anti-aliased smear.
pub fn dashed_line(painter: &egui::Painter, a: Pos2, b: Pos2, color: Color32) {
    let d = b - a;
    let len = d.length();
    if len < 1.0 { return; }
    let dir = d / len;
    let dash = 5.0_f32;
    let gap = 4.0_f32;
    let mut s = 0.0_f32;
    while s < len {
        let e = (s + dash).min(len);
        painter.line_segment(
            [a + dir * s, a + dir * e],
            Stroke::new(1.0_f32, color),
        );
        s = e + gap;
    }
}

/// Entrance progress 0..1 eased (2.10.5 dropdown/popup pop):
/// 180ms ease-out cubic, the app baseline curve.
pub fn entrance(elapsed_secs: f32) -> f32 {
    ease_out_cubic((elapsed_secs / 0.18).clamp(0.0, 1.0))
}

/// Frame-rate independent slide toward a target (2.10.5
/// sidebar shared indicator): exponential approach, ~90ms
/// time constant, snaps when close so it never creeps.
pub fn slide_toward(cur: f32, target: f32, dt: f32) -> f32 {
    let k = 1.0 - (-dt.max(0.0) / 0.09).exp();
    let next = cur + (target - cur) * k;
    if (next - target).abs() < 0.4 { target } else { next }
}

/// Blend two colours (2.10.5 price flash fade).
pub fn blend(a: Color32, b: Color32, f: f32) -> Color32 {
    let f = f.clamp(0.0, 1.0);
    let m = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * f).round() as u8;
    Color32::from_rgb(m(a.r(), b.r()), m(a.g(), b.g()), m(a.b(), b.b()))
}

/// Hover lift 0..1 (2.10.19 full-site audit): hover surfaces
/// used to snap cell->raised / hairline->accent in one frame
/// while every deliberate effect eased. One helper so every
/// hover in the app breathes on the same 140ms curve; the
/// caller blends its own colours/widths by t. Geometry never
/// moves -- only colour/alpha -- so frame alignment (hover
/// frame == element rect, radius 8) is untouched.
pub fn hover_t(ctx: &egui::Context, id: egui::Id, hovered: bool) -> f32 {
    ctx.animate_value_with_time(id, if hovered { 1.0 } else { 0.0 }, 0.14)
        .clamp(0.0, 1.0)
}

/// Staggered entrance (2.10.19): row i of a menu/list starts
/// 18ms after row i-1, capped so long lists never crawl
/// (row 12+ starts together). Same 180ms ease-out cubic
/// baseline; callers fade/slide rows by the returned t.
pub fn entrance_stagger(elapsed_secs: f32, index: usize) -> f32 {
    let delay = (index.min(12) as f32) * 0.018;
    entrance((elapsed_secs - delay).max(0.0))
}

/// Soft elevation shadow (2.10.64 six-layer, Master UI
/// detail; 2.10.19 three-layer before): six layered
/// offset rounded rects (egui has no blur) under floating
/// surfaces -- menus, dropdowns, float cards, hover card,
/// drag label -- one drawing point for every floating
/// surface. Layer spec + strength scaling live in
/// model::shadow_layers; `strength` 0..1 scales alpha
/// with the entrance fade so the shadow grows in with its
/// surface, never before it. Six rect fills, no
/// allocation -- 60fps-safe. Callers must widen their
/// painter clip by model::shadow_extent() (7 sideways,
/// 24 below) or the outer layers clip square.
pub fn soft_shadow(painter: &egui::Painter, rect: Rect, strength: f32) {
    if strength <= 0.01 { return; }
    for (dy, grow, alpha) in hyperliquid_terminal::model::shadow_layers(strength) {
        if alpha == 0 { continue; }
        painter.rect_filled(
            rect.expand(grow).translate(Vec2::new(0.0, dy)),
            8.0 + grow,
            Color32::from_rgba_unmultiplied(0, 0, 0, alpha),
        );
    }
}

/// The same elevation for egui Frame/Window surfaces
/// (picker, cheatsheet, funding card) and egui's own
/// popup/window shadows (context menu, tooltip): egui's
/// Shadow is a true blurred penumbra, tuned to match the
/// six-layer stack's reach (~24px below) and darkness.
/// `strength` scales alpha for entrance fades.
pub fn frame_shadow(strength: f32) -> egui::Shadow {
    let g = strength.clamp(0.0, 1.0);
    egui::Shadow {
        offset: [0, 10],
        blur: 24,
        spread: 0,
        color: Color32::from_rgba_unmultiplied(0, 0, 0, (96.0 * g).round() as u8),
    }
}

/// Enlarged hit rect for a visually small control
/// (2.10.64): grows toward `target` only into the free
/// space granted per side (left, top, right, bottom), so
/// neighbours never overlap. Visual rect and hover frame
/// stay on the original rect -- callers interact with
/// this rect but draw/frame the visual one. Pure logic
/// in model::hit_rect.
pub fn hit_rect(rect: Rect, target: Vec2, free: (f32, f32, f32, f32)) -> Rect {
    let (x0, y0, x1, y1) = hyperliquid_terminal::model::hit_rect(
        (rect.left(), rect.top(), rect.right(), rect.bottom()),
        (target.x, target.y),
        free,
    );
    Rect::from_min_max(Pos2::new(x0, y0), Pos2::new(x1, y1))
}

/// Loading shimmer bar (2.10.19): skeleton placeholders used
/// to pulse alpha in place (reads as blinking); a soft light
/// band now travels left-to-right across the bar, clipped to
/// it, phase-offset per bar so a cell's bars cascade instead
/// of flashing together. Deterministic in time; the caller
/// already repaints while loading.
pub fn shimmer_bar(painter: &egui::Painter, rect: Rect, time: f64, phase: f32, base: Color32) {
    painter.rect_filled(rect, 4.0, base);
    let p = painter.with_clip_rect(rect);
    let cycle = ((time * 0.55) as f32 + phase).rem_euclid(1.6);
    let cx = rect.left() - rect.width() * 0.3 + cycle / 1.6 * rect.width() * 1.6;
    let band = (rect.width() * 0.28).max(18.0);
    for (w, alpha) in [(band, 14.0_f32), (band * 0.55, 26.0), (band * 0.22, 40.0)] {
        p.rect_filled(
            Rect::from_min_size(
                Pos2::new(cx - w / 2.0, rect.top()),
                Vec2::new(w, rect.height()),
            ),
            4.0,
            Color32::from_rgba_unmultiplied(255, 255, 255, alpha as u8),
        );
    }
}

/// Spring pop 0..~1.03 (2.10.50, Motion rule): hand-written
/// damped spring step response for interaction feedback --
/// funding/OI card opening, rank bubble arrival. Stiffness
/// 320, damping 26 (damping >= 18 rule; zeta ~0.73, ~3%
/// overshoot, settles ~0.35s). Pure function of elapsed
/// time, no state, no allocation; callers scale/offset by
/// it and request repaints only while it is still moving.
/// Never used on numbers/data itself -- only the surface
/// arriving -- so nothing readable is distorted.
pub fn spring_pop(elapsed_secs: f32) -> f32 {
    if elapsed_secs <= 0.0 { return 0.0; }
    if elapsed_secs >= 0.6 { return 1.0; }
    let (k, c) = (320.0f32, 26.0f32);
    let w = k.sqrt();
    let zeta = c / (2.0 * w);
    let wd = w * (1.0 - zeta * zeta).sqrt();
    let t = elapsed_secs;
    1.0 - (-zeta * w * t).exp() * ((wd * t).cos() + (zeta * w / wd) * (wd * t).sin())
}

#[cfg(test)]
mod spring_tests {
    use super::spring_pop;
    #[test]
    fn spring_pop_bounds_and_settle() {
        assert_eq!(spring_pop(0.0), 0.0);
        assert_eq!(spring_pop(-1.0), 0.0);
        let mut peak = 0.0f32;
        for i in 0..=120 {
            let v = spring_pop(i as f32 * 0.005);
            assert!(v >= -0.001 && v <= 1.06, "t={} v={v}", i as f32 * 0.005);
            peak = peak.max(v);
        }
        assert!(peak > 1.005 && peak < 1.06, "slight overshoot, peak={peak}");
        assert!((spring_pop(0.6) - 1.0).abs() < 0.001);
        assert!((spring_pop(2.0) - 1.0).abs() < 0.001);
    }
}

/// Tiered cell-wave ripple (2.10.54, Yip: 不是這種
/// 事grip ripple uiux 裡面看): ONE drawing point for
/// both ripple tiers -- Wall 1m violent light pulse and
/// Grid Ripple alarm wave -- parameterised by
/// model::RippleTierSpec so the tiers can never drift
/// into lookalikes.
///
/// The wave travels through the grid itself: each cell
/// at Chebyshev `distance` from the source lights its
/// own frame (semantic colour, radius 8 on the cell
/// rect -- the frame is one concept) plus a pale fill
/// pulse, delayed and weakened per ring by
/// model::ripple_cell_intensity. NO circles are drawn
/// over the cells; callers paint this over the cell
/// background and under the text layer, so numbers stay
/// fully readable for the whole wave. Deterministic in
/// `age_secs`; silent outside the tier duration and
/// beyond the tier's spread. No particle state; callers
/// repaint only while a wave is running.
pub fn ripple_cell_glow(
    painter: &egui::Painter,
    rect: Rect,
    age_secs: f32,
    color: Color32,
    tier: RippleTier,
    strength: f64,
    distance: usize,
) {
    let intensity = ripple_cell_intensity(tier, age_secs * 1000.0, distance);
    // Source mark (spring picked-cell outline, 2.10.57):
    // the alarm source keeps a solid 2px direction-colour
    // inset frame for the whole wave, even between pulse
    // phases, so the origin never reads ambiguous. Alarm
    // tier only; the light tier stays a soft nudge.
    if tier == RippleTier::Alarm && distance == 0 {
        painter.rect_stroke(
            rect.shrink(1.0),
            7.0,
            Stroke::new(2.0_f32, rgba(color, 235.0)),
            StrokeKind::Inside,
        );
    }
    if intensity <= 0.003 {
        return;
    }
    let spec = ripple_tier_spec(tier);
    let (border_peak, fill_peak) = ripple_tier_peak(tier, strength);
    // Pale fill pulse over the cell background (under
    // the text layer): alpha caps keep numbers readable
    // in both themes even at the source peak.
    painter.rect_filled(rect, 8.0, rgba(color, fill_peak * intensity));
    // Frame glow on the cell rect itself: soft halo +
    // core, the border-beam falloff language, both
    // stroked inside the rect so the frame never leaves
    // the cell or doubles. Width steps down per ring so
    // the source frame reads thickest.
    let width_gain = match distance {
        0 => 1.0,
        1 => 0.8,
        2 => 0.65,
        _ => 0.55,
    };
    let core_px = spec.border_px * width_gain;
    let border_a = border_peak * intensity;
    painter.rect_stroke(
        rect.shrink(core_px),
        (8.0 - core_px).max(2.0),
        Stroke::new(core_px * 2.2, rgba(color, border_a * 0.28)),
        StrokeKind::Inside,
    );
    painter.rect_stroke(
        rect.shrink(core_px / 2.0),
        (8.0 - core_px / 2.0).max(2.0),
        Stroke::new(core_px, rgba(color, border_a)),
        StrokeKind::Inside,
    );
}
