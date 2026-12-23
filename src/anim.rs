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

/// Checking wave (2.9.48): a gentle sine wave travelling across
/// the button while the update check runs — the button itself
/// undulates, no dot, no spinner. Two layered waves (soft body
/// + bright crest) clipped to the button.
pub fn checking_wave(painter: &egui::Painter, rect: Rect, time: f64, pal: &Palette) {
    let p = painter.with_clip_rect(rect.shrink(1.0));
    let a = pal.accent;
    let phase = (time * 2.6) as f32;
    for (amp, alpha, width, lag) in [(4.5_f32, 16.0_f32, 5.0_f32, 0.0_f32), (3.2, 64.0, 1.4, 0.7)] {
        let steps = 48;
        let mut prev: Option<Pos2> = None;
        for i in 0..=steps {
            let u = i as f32 / steps as f32;
            let env = (u * std::f32::consts::PI).sin(); // calm at both edges
            let y = rect.center().y + amp * env * (phase - lag + u * 5.2).sin();
            let pos = Pos2::new(rect.left() + 4.0 + u * (rect.width() - 8.0), y);
            if let Some(pr) = prev {
                p.line_segment([pr, pos], Stroke::new(width, rgba(a, alpha)));
            }
            prev = Some(pos);
        }
    }
    // Border breathing in the same rhythm.
    let breathe = 0.5 + 0.5 * phase.sin();
    painter.rect_stroke(
        rect,
        8.0,
        Stroke::new(1.0_f32, rgba(a, 70.0 + 90.0 * breathe)),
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

/// Firework bursting from the button frame (2.9.48): sparks are
/// emitted along the whole perimeter and fly outward along the
/// frame normal with seeded spread, drag and gravity — not from
/// the centre. 28 sparks, ~550ms.
pub fn border_firework(painter: &egui::Painter, rect: Rect, frac: f32, pal: &Palette) {
    let f = frac.clamp(0.0, 1.0);
    let colors = [
        pal.accent,
        pal.up,
        Color32::from_rgb(245, 197, 66),
        Color32::WHITE,
    ];
    for i in 0..28u32 {
        let u = (i as f32 + seed_rand(i * 7 + 1) * 0.8) / 28.0;
        let (origin, normal) = perimeter_point(rect, u);
        let tangent = Vec2::new(-normal.y, normal.x);
        let speed = 26.0 + 30.0 * seed_rand(i * 13 + 5);
        let drift = (seed_rand(i * 29 + 3) - 0.5) * 22.0;
        // Closed-form drag: distance eases out; gravity adds fall.
        let travel = speed * (1.0 - (1.0 - f).powi(2));
        let pos = origin
            + normal * travel
            + tangent * (drift * f)
            + Vec2::new(0.0, 14.0 * f * f);
        let alpha = 235.0 * (1.0 - f).powf(1.4);
        let c = colors[(i % 4) as usize];
        let tail = origin
            + normal * (travel * 0.72)
            + tangent * (drift * f * 0.72)
            + Vec2::new(0.0, 14.0 * f * f * 0.72);
        painter.line_segment([tail, pos], Stroke::new(1.1_f32, rgba(c, alpha * 0.55)));
        painter.circle_filled(pos, 1.7 - 0.8 * f, rgba(c, alpha));
    }
}

/// Border beam (2.10.5, kylig-fx AnimatedBorder::beam pattern
/// self-written): a bright accent head with a fading tail
/// travels the frame perimeter. Used on the Dock showing
/// cell only — one beam at a time, accent as signal.
pub fn border_beam(painter: &egui::Painter, rect: Rect, time: f64, pal: &Palette) {
    let per = 2.0 * (rect.width() + rect.height());
    let head = ((time / 3.2) % 1.0) as f32;
    let tail_len = 0.22_f32; // fraction of perimeter
    let steps = 26;
    let mut prev: Option<Pos2> = None;
    for i in 0..=steps {
        let u = head - tail_len * (i as f32 / steps as f32);
        let (pos, _) = perimeter_point(rect.shrink(0.75), u);
        if let Some(pr) = prev {
            // Only join neighbours: skip the wrap jump.
            if (pos - pr).length() < per * 0.05 {
                let f = 1.0 - i as f32 / steps as f32;
                painter.line_segment(
                    [pr, pos],
                    Stroke::new(1.6_f32, rgba(pal.accent, 30.0 + 200.0 * f * f)),
                );
            }
        }
        prev = Some(pos);
    }
    let (hp, _) = perimeter_point(rect.shrink(0.75), head);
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
