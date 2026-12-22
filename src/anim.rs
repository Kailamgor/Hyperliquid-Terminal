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
use hyperliquid_terminal::model::{ease_out_cubic, smoothstep};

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

/// Showing-cell glow progress (2.9.48 refinement): the old
/// three hard halo rings + flat fill read as coarse bands.
/// Now: many-layer gaussian halo, horizontal gradient body
/// (smoothstep alpha per 2px strip), soft vertical falloff and
/// a feathered leading edge. Width stays linear in time (it
/// encodes remaining seconds); only intensity eases.
pub fn glow_progress(painter: &egui::Painter, rect: Rect, frac: f32, pal: &Palette) {
    let a = pal.accent;
    let f = frac.clamp(0.0, 1.0);
    let strength = 0.45 + 0.55 * ease_out_cubic(f);
    // Halo: 7 layers, alpha falling off smoothly outward.
    for i in 0..7 {
        let t = i as f32 / 6.0;
        let expand = 0.6 + 4.6 * t + 1.2 * ease_out_cubic(f);
        let alpha = 52.0 * (1.0 - t).powi(2) * strength;
        painter.rect_stroke(
            rect.expand(expand),
            8.0 + expand,
            Stroke::new(1.6_f32, rgba(a, alpha)),
            StrokeKind::Middle,
        );
    }
    // Body gradient inside the cell.
    let inner = rect.shrink(1.0);
    let fill_w = (inner.width() * f).max(6.0).min(inner.width());
    let edge = inner.left() + fill_w;
    let strip = 2.0;
    let mut x = inner.left();
    while x < edge {
        let u = (x - inner.left()) / inner.width().max(1.0);
        // Brighter toward the leading edge, feathered at the tip.
        let tip = smoothstep(((edge - x) / 14.0).clamp(0.0, 1.0));
        let alpha = (16.0 + 44.0 * smoothstep(u / f.max(0.02))) * tip * strength;
        let r = Rect::from_min_max(
            Pos2::new(x, inner.top()),
            Pos2::new((x + strip).min(edge), inner.bottom()),
        );
        painter.rect_filled(r, 0.0, rgba(a, alpha));
        x += strip;
    }
    // Vertical sheen: bright core fading to top/bottom edges.
    for (inset, alpha) in [(7.0_f32, 26.0_f32), (4.5, 18.0), (2.0, 10.0)] {
        let core = Rect::from_min_max(
            Pos2::new(inner.left() + 1.0, inner.top() + inset),
            Pos2::new(edge, inner.bottom() - inset),
        );
        if core.height() > 1.0 {
            painter.rect_filled(core, 5.0, rgba(a, alpha * strength));
        }
    }
    // Feathered leading edge.
    for (off, alpha, w) in [(-5.0_f32, 36.0_f32, 5.0_f32), (-2.5, 80.0, 3.0), (-0.75, 215.0, 1.5)] {
        let ex = edge + off;
        if ex > inner.left() + 2.0 {
            painter.line_segment(
                [Pos2::new(ex, inner.top() + 3.5), Pos2::new(ex, inner.bottom() - 3.5)],
                Stroke::new(w, rgba(a, alpha * strength)),
            );
        }
    }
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
