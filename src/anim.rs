//! Unified animation language (2.9.48).
//!
//! Patterns adapted from open-source references (see NOTICE.md):
//! Libraries.dev (Jakub Antalik, MIT) Border beam + Thinking
//! orbs (2.10.15) — travelling border glow with bloom layers
//! and pulse-inner breathing; dotted-orb waiting indicator
//! (searching scan meridian) beside a text label for waits
//! >=2s. React/npm originals cannot run in egui, so the
//! patterns are re-implemented here; no code copied.
//! egui_animate / egui_animation (MIT OR Apache-2.0) — normalized
//! 0..1 progress driving a scoped painter; ConfettiKit (MIT) —
//! rectangle-perimeter emitter, seeded deterministic particles,
//! closed-form gravity/drag/fade. No code copied; egui painter
//! implementation written for this app because egui_animate only
//! transitions Ui state (no particles/hold/glow) and ConfettiKit
//! is SwiftUI.
//!
//! One style everywhere: dark-slate hold surface, dark overlay
//! sweeping left-to-right linearly (old hold animation), accent
//! only as signal, soft multi-layer falloff instead of hard
//! bands, fireworks bursting from the button frame.

use crate::theme::Palette;
use egui::{Color32, Pos2, Rect, Stroke, StrokeKind, Vec2};
use hyperliquid_terminal::model::ease_out_cubic;

fn rgba(c: Color32, a: f32) -> Color32 {
    Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), a.clamp(0.0, 255.0) as u8)
}

/// Dark hold surface + charge-up effect (2.9.48 base,
/// 2.10.16 effect created for hold-to-confirm): the base is
/// the raised dark slate from the user's Hold to Dock button;
/// holding sweeps a darker overlay across it, linear in time
/// (old animation — width stays truthful). On top of the
/// sweep, a charge front builds as the hold progresses:
/// the leading edge becomes a glowing energy column (bloom
/// halo + white-hot core) that brightens and widens with
/// progress, seeded sparks grind off the front and drift
/// back over the filled side, and a charge arc lights the
/// rounded frame in proportion to progress with a glowing
/// head. Past 75% the frame pulses with tension so the
/// final stretch feels loaded before it fires. Everything
/// is a deterministic function of `frac` (frac is the clock:
/// it runs 0..1 over the hold), so releasing early simply
/// runs the charge back down — no state, no extra repaint
/// timer. Completion fireworks stay with the callers that
/// already had them; mode buttons still get none.
/// Returns nothing; callers draw glyph/text on top.
pub fn hold_surface(painter: &egui::Painter, rect: Rect, frac: f32, accent_border: bool, pal: &Palette) {
    painter.rect_filled(rect, 8.0, pal.raised_bg);
    let a = pal.accent;
    painter.rect_filled(rect, 8.0, rgba(a, if accent_border { 26.0 } else { 14.0 }));
    let f = frac.clamp(0.0, 1.0);
    if f > 0.0 {
        // Charge build-up curve: gentle start, loaded finish.
        let g = f * f * (3.0 - 2.0 * f); // smoothstep
        let tension = ((f - 0.75) / 0.25).clamp(0.0, 1.0);
        // Dark overlay, inset 1px so it never pierces the frame.
        let inner = rect.shrink(1.0);
        let mut fill = inner;
        fill.set_width(inner.width() * f);
        painter.rect_filled(fill, 7.0, Color32::from_rgba_unmultiplied(4, 8, 12, 118));
        // Soft leading edge: three thinning dark strips.
        for (w, alpha) in [(9.0_f32, 34.0_f32), (5.0, 58.0), (2.0, 92.0)] {
            let x = fill.right() - w / 2.0;
            if x > inner.left() + 2.0 {
                painter.line_segment(
                    [Pos2::new(x, inner.top() + 3.0), Pos2::new(x, inner.bottom() - 3.0)],
                    Stroke::new(w, Color32::from_rgba_unmultiplied(4, 8, 12, alpha as u8)),
                );
            }
        }
        // Energy front: bloom column at the leading edge,
        // widening/brightening with charge; white-hot core.
        let fx = fill.right() - 0.75;
        let top = inner.top() + 3.0;
        let bot = inner.bottom() - 3.0;
        if fx > inner.left() + 2.0 {
            painter.line_segment([Pos2::new(fx, top), Pos2::new(fx, bot)],
                Stroke::new(5.0 + 7.0 * g + 4.0 * tension, rgba(a, 26.0 + 52.0 * g)));
            painter.line_segment([Pos2::new(fx, top), Pos2::new(fx, bot)],
                Stroke::new(2.2 + 2.4 * g, rgba(a, 90.0 + 110.0 * g)));
            painter.line_segment([Pos2::new(fx, top + 1.0), Pos2::new(fx, bot - 1.0)],
                Stroke::new(1.5_f32,
                    rgba(blend(a, Color32::WHITE, 0.35 + 0.45 * g), 190.0 + 65.0 * g)));
            // Sparks grinding off the front: seeded, born at
            // the front, drifting back-left and up over the
            // filled side, fading as they age. Count and
            // brightness scale with charge.
            let p = painter.with_clip_rect(inner);
            let sparks = 22u32;
            for i in 0..sparks {
                let seed = 4100 + i * 17;
                // Each spark cycles twice over a full hold,
                // phase-offset by seed; age 0..1 in its cycle.
                let age = (f * 2.0 + seed_rand(seed)).fract();
                let born_y = top + seed_rand(seed + 3) * (bot - top);
                let back = (10.0 + 26.0 * seed_rand(seed + 5)) * age;
                let rise = (6.0 + 14.0 * seed_rand(seed + 7)) * age;
                let pos = Pos2::new(fx - back, born_y - rise + 8.0 * age * age);
                let life = (1.0 - age) * (0.25 + 0.75 * g);
                if life < 0.04 { continue; }
                let c = if i % 4 == 0 {
                    Color32::from_rgb(245, 197, 66) // gold fleck
                } else {
                    blend(a, Color32::WHITE, 0.5)
                };
                p.circle_filled(pos, 3.4 * life + 0.8, rgba(c, 90.0 * life));
                p.circle_filled(pos, 1.8 * life + 0.5, rgba(c, 245.0 * life));
            }
        }
        // Charge arc on the rounded frame: lit length is the
        // progress fraction of the perimeter (arc-length
        // parametrised, follows the radius-8 corners), with
        // a glowing head at the charge point. Starts at the
        // top-left corner run so it reads left-to-right with
        // the sweep.
        let frame = rect.shrink(0.75);
        let radius = 8.0 - 0.75;
        let steps = 48;
        let mut prev: Option<Pos2> = None;
        for i in 0..=steps {
            let u = f * i as f32 / steps as f32;
            let pos = rounded_perimeter_point(frame, radius, u - 0.02);
            if let Some(pr) = prev {
                let head_g = i as f32 / steps as f32; // brighter near head
                painter.line_segment([pr, pos],
                    Stroke::new(3.2_f32, rgba(a, (30.0 + 60.0 * head_g) * (0.4 + 0.6 * g))));
                painter.line_segment([pr, pos],
                    Stroke::new(1.6_f32, rgba(blend(a, Color32::WHITE, 0.3 * head_g),
                        (120.0 + 120.0 * head_g) * (0.4 + 0.6 * g))));
            }
            prev = Some(pos);
        }
        if let Some(hp) = prev {
            painter.circle_filled(hp, 4.6 + 1.6 * tension, rgba(a, 52.0 + 60.0 * g));
            painter.circle_filled(hp, 2.4, rgba(blend(a, Color32::WHITE, 0.65), 240.0));
        }
    }
    // Frame: accent while holding; past 75% it pulses with
    // tension (frac-driven phase, ~3 pulses over the final
    // quarter) so release-vs-fire is felt, not just seen.
    let tension = ((f - 0.75) / 0.25).clamp(0.0, 1.0);
    let pulse = if tension > 0.0 {
        0.5 + 0.5 * (f * 75.0).sin()
    } else { 0.0 };
    painter.rect_stroke(
        rect,
        8.0,
        Stroke::new(
            if accent_border || f > 0.0 { 1.5_f32 + 0.7 * tension * pulse } else { 1.0_f32 },
            if accent_border || f > 0.0 {
                rgba(pal.accent, 255.0 - 70.0 * tension * (1.0 - pulse))
            } else { pal.border },
        ),
        StrokeKind::Inside,
    );
}

/// Checking wave (2.9.48, 2.10.11 calm -> agitated):
/// progress 0..1 over the random 2-3s minimum. Starts as a
/// slow shallow swell and builds: amplitude, frequency,
/// speed and brightness all rise, a second harmonic chop
/// fades in late, and the border breathing quickens — the
/// button visibly gets restless before it completes.
pub fn checking_wave(painter: &egui::Painter, rect: Rect, time: f64, progress: f32, pal: &Palette) {
    let p = painter.with_clip_rect(rect.shrink(1.0));
    let a = pal.accent;
    let g = progress.clamp(0.0, 1.0);
    let ease = g * g * (3.0 - 2.0 * g); // smoothstep build-up
    let speed = 1.6 + 5.2 * ease;
    let phase = (time * speed as f64) as f32;
    let waves = [
        (2.2 + 4.6 * ease, 10.0 + 26.0 * ease, 5.0_f32, 0.0_f32),
        (1.6 + 3.4 * ease, 40.0 + 90.0 * ease, 1.4, 0.7),
        // Late chop: only appears in the last half.
        (2.6 * (ease - 0.45).max(0.0) * 1.8, 70.0 * (ease - 0.45).max(0.0) * 1.8, 1.1, 1.9),
    ];
    for (amp, alpha, width, lag) in waves {
        if amp < 0.05 || alpha < 1.0 { continue; }
        let steps = 64;
        let mut prev: Option<Pos2> = None;
        for i in 0..=steps {
            let u = i as f32 / steps as f32;
            let env = (u * std::f32::consts::PI).sin(); // calm at both edges
            let freq = 3.4 + 5.4 * ease;
            let y = rect.center().y
                + amp * env * (phase - lag + u * freq).sin()
                + amp * 0.35 * ease * env * (phase * 1.7 - lag + u * freq * 2.3).sin();
            let pos = Pos2::new(rect.left() + 4.0 + u * (rect.width() - 8.0), y);
            if let Some(pr) = prev {
                p.line_segment([pr, pos], Stroke::new(width, rgba(a, alpha)));
            }
            prev = Some(pos);
        }
    }
    // Thinking orb at the right end (2.10.15): dotted
    // searching globe beside the label, clear of the text.
    thinking_orb(painter, Pos2::new(rect.right() - 16.0, rect.center().y),
        8.0, time, progress, a);
    // Border breathing quickens and brightens with agitation.
    let breathe = 0.5 + 0.5 * (phase * (1.0 + ease)).sin();
    painter.rect_stroke(
        rect,
        8.0,
        Stroke::new(1.0 + 0.8 * ease, rgba(a, 50.0 + 60.0 * ease + 110.0 * breathe * (0.4 + 0.6 * ease))),
        StrokeKind::Inside,
    );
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

/// Firework bursting from the button frame (2.9.48,
/// 2.10.11 luxurious): three staggered waves of sparks
/// from the whole perimeter — gold/accent/green/white/
/// pink — with glow halos, long trails, star sparkles on
/// the brightest heads and gravity fall. ~1.1s total
/// (caller frac), still seeded/deterministic.
pub fn border_firework(painter: &egui::Painter, rect: Rect, frac: f32, pal: &Palette) {
    let f = frac.clamp(0.0, 1.0);
    let colors = [
        pal.accent,
        pal.up,
        Color32::from_rgb(245, 197, 66),
        Color32::WHITE,
        Color32::from_rgb(244, 114, 182),
    ];
    // (wave delay, spark count, speed scale)
    for (wave, delay, count, scale) in
        [(0u32, 0.0_f32, 36u32, 1.0_f32), (1, 0.18, 28, 0.78), (2, 0.38, 20, 0.58)]
    {
        let lf = ((f - delay) / (1.0 - delay)).clamp(0.0, 1.0);
        if lf <= 0.0 { continue; }
        for i in 0..count {
            let seed = wave * 1000 + i;
            let u = (i as f32 + seed_rand(seed * 7 + 1) * 0.8) / count as f32;
            let (origin, normal) = perimeter_point(rect, u);
            let tangent = Vec2::new(-normal.y, normal.x);
            let speed = (34.0 + 52.0 * seed_rand(seed * 13 + 5)) * scale;
            let drift = (seed_rand(seed * 29 + 3) - 0.5) * 34.0;
            let travel = speed * (1.0 - (1.0 - lf).powi(2));
            let pos = origin
                + normal * travel
                + tangent * (drift * lf)
                + Vec2::new(0.0, 26.0 * lf * lf);
            let alpha = 245.0 * (1.0 - lf).powf(1.25);
            let c = colors[((seed + wave) % 5) as usize];
            let tail = origin
                + normal * (travel * 0.62)
                + tangent * (drift * lf * 0.62)
                + Vec2::new(0.0, 26.0 * lf * lf * 0.62);
            // Glow halo + trail + bright head.
            painter.circle_filled(pos, 4.2 - 2.2 * lf, rgba(c, alpha * 0.16));
            painter.line_segment([tail, pos], Stroke::new(1.3_f32, rgba(c, alpha * 0.55)));
            painter.circle_filled(pos, 2.0 - 0.9 * lf, rgba(c, alpha));
            // Star sparkle on every fifth head, late twinkle.
            if i % 5 == 0 && lf > 0.25 {
                let r = 3.0 + 3.0 * (lf * 9.0 + seed_rand(seed) * 6.28).sin().abs();
                let sa = alpha * 0.7;
                painter.line_segment(
                    [pos + Vec2::new(-r, 0.0), pos + Vec2::new(r, 0.0)],
                    Stroke::new(1.0_f32, rgba(c, sa)));
                painter.line_segment(
                    [pos + Vec2::new(0.0, -r), pos + Vec2::new(0.0, r)],
                    Stroke::new(1.0_f32, rgba(c, sa)));
            }
        }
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

/// Thinking orb (2.10.15, Libraries.dev Thinking orbs
/// pattern, "searching" state): dotted globe with a scan
/// meridian sweeping it, beside the Checking label. Only
/// for waits >=2s (Checking runs a random 2-3s minimum);
/// dot size/alpha follow sphere depth, rotation and
/// brightness build with progress (calm -> agitated, same
/// build-up as the checking wave behind it).
pub fn thinking_orb(painter: &egui::Painter, center: Pos2, radius: f32, time: f64, progress: f32, color: Color32) {
    let g = progress.clamp(0.0, 1.0);
    let ease = g * g * (3.0 - 2.0 * g);
    let rot = (time * (1.1 + 2.6 * ease as f64)) as f32;
    let tilt = 0.42_f32;
    let (st, ct) = tilt.sin_cos();
    // Latitude rings x longitude points on a unit sphere.
    for ring in -3i32..=3 {
        let lat = ring as f32 * 0.38;
        let (sl, cl) = lat.sin_cos();
        let n = if ring == 0 { 14 } else { 11 };
        for j in 0..n {
            let lon = j as f32 / n as f32 * std::f32::consts::TAU + rot;
            let (so, co) = lon.sin_cos();
            // Sphere point, rotate about Y (lon), tilt about X.
            let (x, y, z) = (cl * co, sl, cl * so);
            let y2 = y * ct - z * st;
            let z2 = y * st + z * ct;
            let depth = (z2 + 1.0) / 2.0; // 0 back, 1 front
            // Scan meridian: longitude band near the sweep
            // phase lights up brighter/larger.
            let scan = ((lon - rot * 1.7).rem_euclid(std::f32::consts::TAU)
                - std::f32::consts::PI).abs();
            let scan_g = (1.0 - scan / 0.55).clamp(0.0, 1.0);
            let alpha = (36.0 + 150.0 * depth + 90.0 * scan_g * depth)
                * (0.75 + 0.45 * ease);
            let r = radius * (0.055 + 0.075 * depth + 0.05 * scan_g);
            let pos = Pos2::new(center.x + x * radius, center.y - y2 * radius);
            painter.circle_filled(pos, r.max(0.55), rgba(color, alpha));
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

/// Soft elevation shadow (2.10.19): three layered offset
/// rounded rects (egui has no blur) under floating surfaces
/// -- menus, hover card, popup, drag label -- replacing the
/// assorted one/two-layer shadows each surface hand-rolled.
/// `strength` 0..1 scales alpha with the entrance fade so
/// the shadow grows in with its surface, never before it.
pub fn soft_shadow(painter: &egui::Painter, rect: Rect, strength: f32) {
    let g = strength.clamp(0.0, 1.0);
    if g <= 0.01 { return; }
    for (dy, grow, alpha) in [(9.0_f32, 2.0_f32, 30.0_f32), (5.0, 1.0, 42.0), (2.0, 0.0, 52.0)] {
        painter.rect_filled(
            rect.expand(grow).translate(Vec2::new(0.0, dy)),
            8.0 + grow,
            Color32::from_rgba_unmultiplied(0, 0, 0, (alpha * g) as u8),
        );
    }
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
