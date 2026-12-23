//! Unified animation language (2.9.48).
//!
//! Patterns adapted from open-source references (see NOTICE.md):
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

/// Dark hold surface + dark overlay fill (2.9.48): the base is
/// the raised dark slate from the user's Hold to Dock button;
/// holding sweeps a darker overlay across it, linear in time
/// (old animation), with a soft leading edge. Returns nothing;
/// callers draw glyph/text on top.
pub fn hold_surface(painter: &egui::Painter, rect: Rect, frac: f32, accent_border: bool, pal: &Palette) {
    painter.rect_filled(rect, 8.0, pal.raised_bg);
    let a = pal.accent;
    painter.rect_filled(rect, 8.0, rgba(a, if accent_border { 26.0 } else { 14.0 }));
    let f = frac.clamp(0.0, 1.0);
    if f > 0.0 {
        // Dark overlay, inset 1px so it never pierces the frame.
        let inner = rect.shrink(1.0);
        let mut fill = inner;
        fill.set_width(inner.width() * f);
        painter.rect_filled(fill, 7.0, Color32::from_rgba_unmultiplied(4, 8, 12, 118));
        // Soft leading edge: three thinning dark strips + accent hairline.
        for (w, alpha) in [(9.0_f32, 34.0_f32), (5.0, 58.0), (2.0, 92.0)] {
            let x = fill.right() - w / 2.0;
            if x > inner.left() + 2.0 {
                painter.line_segment(
                    [Pos2::new(x, inner.top() + 3.0), Pos2::new(x, inner.bottom() - 3.0)],
                    Stroke::new(w, Color32::from_rgba_unmultiplied(4, 8, 12, alpha as u8)),
                );
            }
        }
        painter.line_segment(
            [
                Pos2::new(fill.right() - 0.75, inner.top() + 4.0),
                Pos2::new(fill.right() - 0.75, inner.bottom() - 4.0),
            ],
            Stroke::new(1.5_f32, rgba(a, 210.0)),
        );
    }
    painter.rect_stroke(
        rect,
        8.0,
        Stroke::new(
            if accent_border || f > 0.0 { 1.5_f32 } else { 1.0_f32 },
            if accent_border || f > 0.0 { pal.accent } else { pal.border },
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

/// Border beam (2.10.5 pattern self-written): accent head
/// with fading tail travels the frame perimeter, following
/// the rounded corners (2.10.9). Dock showing cell only.
pub fn border_beam(painter: &egui::Painter, rect: Rect, time: f64, pal: &Palette) {
    let frame = rect.shrink(0.75);
    let radius = 8.0 - 0.75;
    let per = 2.0 * (frame.width() + frame.height());
    let head = ((time / 3.2) % 1.0) as f32;
    let steps = 40;
    let mut prev: Option<Pos2> = None;
    for i in 0..=steps {
        let u = head - 0.22 * (i as f32 / steps as f32);
        let pos = rounded_perimeter_point(frame, radius, u);
        if let Some(pr) = prev {
            if (pos - pr).length() < per * 0.05 {
                let f = 1.0 - i as f32 / steps as f32;
                painter.line_segment([pr, pos],
                    Stroke::new(1.6_f32, rgba(pal.accent, 30.0 + 200.0 * f * f)));
            }
        }
        prev = Some(pos);
    }
    let hp = rounded_perimeter_point(frame, radius, head);
    painter.circle_filled(hp, 2.2, rgba(pal.accent, 235.0));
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
