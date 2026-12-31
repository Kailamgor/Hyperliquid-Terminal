//! Settings page (full-width UI): grouped cards (Appearance / Chart /
//! Data / System), each row = label + one-line description on the
//! left, a fit-for-purpose control on the right:
//!   - 2/3/4-way choices  -> segmented control (active highlighted)
//!   - on/off             -> pill switch (custom drawn, not checkbox)
//!   - numbers            -> stepper (- value +) with unit
//!   - actions            -> button; destructive = red + confirm step
//! Every change applies immediately and is saved to SQLite by the
//! caller, which shows a small "saved" hint.

use crate::i18n::T;
use crate::anim;
use crate::theme;
use crate::util::{set_settings_dropdown_open, DbMaintState, DbMaintStatus, HoverTextGate};
use egui::{Color32, Pos2, Rect, RichText, Sense, Ui, Vec2};
use hyperliquid_terminal::model::{Scope, TIMEFRAMES};
use hyperliquid_terminal::settings::{
    Lang, Settings, ThemeMode,
};

#[derive(PartialEq)]
pub enum SettingsAction {
    None,
    ClearData,
    ExportCsv,
}

const SEG_H: f32 = 30.0;
/// Below this card-inner width the label stacks above the control
/// instead of squeezing both columns.
const STACK_BELOW: f32 = 620.0;
/// Settings control column cap (2.9.39): wide enough for a
/// slider + value pill, narrow enough to sit next to its label.
const CONTROL_MAX_W: f32 = 460.0;

/// One settings row: label + description left, control in a
/// capped column right after it (2.9.39: controls used to span
/// ~60% of a wide card, so the eye had to travel far from the
/// label to its control; now the label column is capped, the
/// control column is capped at CONTROL_MAX_W, and every control
/// shares the same left and right edges — one straight scan
/// column paired with the labels, leftover card width stays
/// empty on the right). Narrow windows stack label above the
/// (still capped) control.
fn row<R>(
    ui: &mut Ui,
    label: &str,
    desc: &str,
    control: impl FnOnce(&mut Ui, f32) -> R,
) -> R {
    // Pixel-reverse from the actual cursor to the clip
    // right edge (2.10.0): available_width/clip width alone
    // over-reported when the row starts inset inside the
    // card, cutting the control column's right half off.
    let avail = ui.available_rect_before_wrap();
    let total = (ui.clip_rect().right().min(avail.right()) - avail.left())
        .min(avail.width())
        .max(0.0);
    let out = if total < STACK_BELOW {
        ui.label(RichText::new(label).strong());
        ui.label(RichText::new(desc).small().weak());
        ui.add_space(6.0);
        control(ui, total.min(CONTROL_MAX_W))
    } else {
        let label_w = (total * 0.34).clamp(240.0, 380.0);
        let control_w = (total - label_w - 24.0).clamp(0.0, CONTROL_MAX_W);
        let mut out = None;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            ui.allocate_ui_with_layout(
                Vec2::new(label_w, 0.0),
                egui::Layout::top_down(egui::Align::Min),
                |ui| {
                    ui.set_width(label_w);
                    ui.label(RichText::new(label).strong());
                    ui.label(RichText::new(desc).small().weak());
                },
            );
            ui.add_space(24.0);
            ui.allocate_ui_with_layout(
                Vec2::new(control_w, 0.0),
                egui::Layout::top_down(egui::Align::Min),
                |ui| {
                    ui.set_width(control_w);
                    out = Some(control(ui, control_w));
                },
            );
        });
        out.unwrap()
    };
    // Hermes row divider: hairline between rows pairs each
    // label with its control while scanning down the card.
    ui.add_space(6.0);
    let (line_rect, _) =
        ui.allocate_exact_size(Vec2::new(ui.available_width(), 1.0), Sense::hover());
    ui.painter().line_segment(
        [line_rect.left_center(), line_rect.right_center()],
        egui::Stroke::new(1.0_f32, egui::Color32::from_rgba_unmultiplied(140, 155, 170, 44)),
    );
    ui.add_space(10.0);
    out
}

/// Settings cells do NOT adjust on hover + wheel (2.9.39,
/// owner: "setting \u{9801}\u{4e0d}\u{8981}\u{6efe}\u{8f2a}"): controls change by
/// click / drag / dropdown only, and the wheel scrolls the
/// settings page as usual everywhere. Kept as a stub so
/// every control call site stays uniform.
fn wheel_steps(_ui: &Ui, _rect: Rect, _salt: &str) -> i32 {
    0
}

/// Segmented control: all options visible, active one highlighted
/// with the accent colour. Returns true if the selection changed.
fn segmented<T: Copy + PartialEq>(
    ui: &mut Ui,
    pal: &theme::Palette,
    salt: &str,
    current: &mut T,
    options: &[(T, &str)],
    width: f32,
) -> bool {
    let mut changed = false;
    // Segments share the whole control column equally.
    let total_w = width.min(ui.available_width()).max(0.0);
    let seg_w = total_w / options.len().max(1) as f32;
    let (rect, _) = ui.allocate_exact_size(Vec2::new(total_w, SEG_H), Sense::hover());
    let painter = ui.painter_at(rect);
    // track: recessed inset surface (2.9.45 control language)
    painter.rect_filled(rect, 8.0, pal.inset_bg);
    painter.rect_stroke(rect, 8.0, egui::Stroke::new(1.0_f32, pal.border), egui::StrokeKind::Inside);
    for (i, (value, label)) in options.iter().enumerate() {
        let seg = Rect::from_min_size(
            Pos2::new(rect.left() + seg_w * i as f32, rect.top()),
            Vec2::new(seg_w, SEG_H),
        );
        // Hit area (2.10.64): segments are contiguous in
        // x (no sideways growth or siblings steal), hit
        // grows +-7y to 44 into row spacing/divider gap.
        let resp = ui.interact(
            anim::hit_rect(seg, Vec2::new(seg_w, 44.0), (0.0, 7.0, 0.0, 7.0)),
            ui.id().with(("seg", salt, i, label)),
            Sense::click(),
        );
        let active = *current == *value;
        if active {
            // Active = tint + accent frame + accent text,
            // never a solid accent slab (2.9.45).
            painter.rect(seg.shrink(2.0), 6.0, pal.active_bg,
                egui::Stroke::new(1.0_f32, pal.accent),
                egui::StrokeKind::Inside);
        } else if resp.hovered() {
            painter.rect_filled(seg.shrink(2.0), 6.0, pal.hover_bg);
        }
        let color = if active { pal.accent } else { pal.muted };
        painter.text(
            seg.center(),
            egui::Align2::CENTER_CENTER,
            label,
            egui::FontId::proportional(if seg_w < 72.0 { 11.5 } else { 13.0 }),
            color,
        );
        if resp.clicked() && !active {
            *current = *value;
            changed = true;
        }
    }
    // Hover wheel moves the selection (clamped at both ends,
    // so TF / points never wrap).
    let steps = wheel_steps(ui, rect, salt);
    if steps != 0 && !options.is_empty() {
        let idx = options.iter().position(|(v, _)| v == current).unwrap_or(0);
        let next = (idx as i32 - steps).clamp(0, options.len() as i32 - 1) as usize;
        if options[next].0 != *current {
            *current = options[next].0;
            changed = true;
        }
    }
    changed
}

/// Segmented theme control: painter-drawn sun/moon/monitor icons
/// only (no text labels; hover tooltip explains).
fn segmented_theme(
    ui: &mut Ui,
    pal: &theme::Palette,
    current: &mut ThemeMode,
    options: &[(ThemeMode, &str)],
    width: f32,
) -> bool {
    let mut changed = false;
    // Theme picker fills the whole control column (2.9.16):
    // segments share the width equally like every other group.
    let total_w = width.min(ui.available_width()).max(0.0);
    let seg_w = total_w / options.len().max(1) as f32;
    let h = SEG_H;
    let (rect, _) = ui.allocate_exact_size(Vec2::new(total_w, h), Sense::hover());
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 8.0, pal.inset_bg);
    painter.rect_stroke(rect, 8.0, egui::Stroke::new(1.0_f32, pal.border), egui::StrokeKind::Inside);
    for (i, (value, label)) in options.iter().enumerate() {
        let seg = Rect::from_min_size(
            Pos2::new(rect.left() + seg_w * i as f32, rect.top()),
            Vec2::new(seg_w, h),
        );
        let resp = ui.interact(
            anim::hit_rect(seg, Vec2::new(seg_w, 44.0), (0.0, 7.0, 0.0, 7.0)),
            ui.id().with(("seg", "theme", i, label)),
            Sense::click(),
        );
        let active = *current == *value;
        let seg_bg = if active {
            painter.rect(seg.shrink(2.0), 6.0, pal.active_bg,
                egui::Stroke::new(1.0_f32, pal.accent),
                egui::StrokeKind::Inside);
            pal.active_bg
        } else if resp.hovered() {
            painter.rect_filled(seg.shrink(2.0), 6.0, pal.hover_bg);
            pal.hover_bg
        } else {
            pal.inset_bg
        };
        let color = if active { pal.accent } else { pal.muted };
        // Icon only (no text label), bigger, tooltip explains.
        theme::draw_theme_icon(&painter, *value, seg.center(), 17.0, color, seg_bg);
        let resp = resp.hover_text(*label);
        if resp.clicked() && !active {
            *current = *value;
            changed = true;
        }
    }
    let steps = wheel_steps(ui, rect, "theme");
    if steps != 0 && !options.is_empty() {
        let idx = options.iter().position(|(v, _)| v == current).unwrap_or(0);
        let next = (idx as i32 - steps).clamp(0, options.len() as i32 - 1) as usize;
        if options[next].0 != *current {
            *current = options[next].0;
            changed = true;
        }
    }
    changed
}

/// Pill switch for on/off settings, right-aligned in its column.
/// Returns true if toggled.
fn switch(ui: &mut Ui, pal: &theme::Palette, salt: &str, on: &mut bool, width: f32) -> bool {
    // Toggle sits at the far right at normal size (2.9.17,
    // user-set), not stretched across the whole row.
    let total = width.min(ui.available_width()).max(0.0);
    let toggle_w = 52.0_f32.min(total);
    let mut changed = false;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 0.0;
        ui.add_space((total - toggle_w).max(0.0));
        changed = switch_inner(ui, pal, salt, on, toggle_w);
    });
    changed
}

fn switch_inner(ui: &mut Ui, pal: &theme::Palette, salt: &str, on: &mut bool, _width: f32) -> bool {
    // Fixed geometry (2.9.34): track is always exactly
    // 52x28pt and the knob a true circle of constant radius,
    // whatever the column width / font scale / DPI — layout
    // can only move the toggle, never stretch it skew.
    let size = Vec2::new(52.0, 28.0);
    let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
    let ppp0 = ui.ctx().pixels_per_point().max(0.5);
    // Snap the RIGHT edge (2.9.34): every toggle's right edge
    // lands on the same physical pixel column as the other
    // controls — one straight line, no per-row drift.
    let rect = Rect::from_min_size(
        Pos2::new(
            (rect.right() * ppp0).round() / ppp0 - size.x,
            (rect.min.y * ppp0).round() / ppp0,
        ),
        size,
    );
    // Hit area (2.10.64): track stays 52x28, hit grows
    // -8/+4x (empty column left, card margin right) and
    // -8/+6y (row spacing above; +6 stops at the divider
    // / the font slider 6pt below the font-auto switch).
    let resp = ui.interact(
        anim::hit_rect(rect, Vec2::new(64.0, 44.0), (8.0, 8.0, 4.0, 6.0)),
        ui.id().with(("switch-hit", salt)),
        Sense::click(),
    );
    if resp.clicked() {
        *on = !*on;
    }
    let painter = ui.painter_at(rect);
    // On = active tint + accent frame (2.9.45: accent is
    // a signal, not a slab); knob carries the accent.
    // Knob slides and track/frame/knob colours travel with
    // it (2.10.19: colours used to snap while the knob was
    // still moving, so the switch read as two animations).
    let t = ui.ctx().animate_value_with_time(
        ui.id().with(("switch-t", salt)),
        if *on { 1.0 } else { 0.0 },
        0.16,
    ).clamp(0.0, 1.0);
    painter.rect_filled(rect, 14.0, anim::blend(pal.inset_bg, pal.active_bg, t));
    painter.rect_stroke(rect, 14.0, egui::Stroke::new(1.0_f32,
        anim::blend(pal.border, pal.accent, t)), egui::StrokeKind::Inside);
    // Off-state catches the light (2.10.64, Master UI
    // detail): a one-edge highlight along the track's top
    // inner rim, so an off toggle reads as a raised pill
    // instead of a dark hole -- in the dark neon theme the
    // inset track nearly matched the card, in light
    // Morandi it read flat grey. Fades out with t as the
    // accent takes over; geometry 52x28 / knob r11 and the
    // on-state are unchanged.
    if t < 0.99 {
        let alpha = (if pal.dark { 72.0 } else { 170.0 }) * (1.0 - t);
        let r = 12.5_f32;
        let cy = rect.center().y;
        let cl = Pos2::new(rect.left() + 14.0, cy);
        let cr = Pos2::new(rect.right() - 14.0, cy);
        let mut pts: Vec<Pos2> = Vec::with_capacity(18);
        for i in 0..=6 {
            let a = std::f32::consts::PI + (i as f32 / 6.0) * std::f32::consts::FRAC_PI_2;
            pts.push(Pos2::new(cl.x + r * a.cos(), cy + r * a.sin()));
        }
        for i in 1..=6 {
            let a = 1.5 * std::f32::consts::PI + (i as f32 / 6.0) * std::f32::consts::FRAC_PI_2;
            pts.push(Pos2::new(cr.x + r * a.cos(), cy + r * a.sin()));
        }
        painter.add(egui::Shape::line(
            pts,
            egui::Stroke::new(
                1.2_f32,
                Color32::from_rgba_unmultiplied(255, 255, 255, alpha as u8),
            ),
        ));
    }
    // Knob is a true circle (2.9.3): radius from track height
    // only, centre pixel-snapped, never stretched by layout.
    let knob_r = 11.0_f32; // constant: true circle, never derived from layout
    let travel = 52.0 - 2.0 * (knob_r + 3.0);
    let ppp = ui.ctx().pixels_per_point().max(0.5);
    let snap = |v: f32| (v * ppp).round() / ppp;
    let knob_c = Pos2::new(
        snap(rect.left() + knob_r + 3.0 + t.clamp(0.0, 1.0) * travel),
        snap(rect.center().y),
    );
    painter.circle_filled(knob_c, knob_r,
        anim::blend(pal.muted, pal.accent, t));
    painter.circle_stroke(
        knob_c,
        knob_r,
        egui::Stroke::new(1.0_f32, pal.border),
    );
    // Hover wheel: up = off, down = on (2.9.22 reversed).
    let steps = wheel_steps(ui, rect, salt);
    if steps != 0 {
        let want = steps > 0;
        if *on != want {
            *on = want;
            return true;
        }
    }
    resp.clicked()
}

/// Drag value label on a slider knob (2.10.18, replacing
/// the 2.10.17 drag sparkler -- that request was a typo):
/// while dragging, a small label follows the knob showing
/// the live value, so the number is at the hand and not
/// only in the fixed pill at the right. Foreground layer
/// so the bubble can float over the row above; bounds are
/// the screen, so it clamps/flips instead of leaving the
/// window. `fake` pins it for screenshots.
fn slider_drag_label(
    ui: &Ui,
    pal: &theme::Palette,
    knob_c: Pos2,
    text: &str,
    resp: &egui::Response,
    fake: bool,
) {
    if !fake && !resp.dragged() { return; }
    let painter = ui.ctx().layer_painter(egui::LayerId::new(
        egui::Order::Foreground,
        egui::Id::new("drag-label"),
    ));
    let bounds = ui.ctx().screen_rect();
    anim::drag_label(&painter, knob_c, text, bounds, pal);
}

/// Value slider (2.9.27): drag the knob, click the track, or
/// hover + wheel (up = increase, numeric-cell direction).
/// Geometry is distortion-proof by construction: the control
/// allocates one exact rect, the track is derived from that
/// rect only, the knob is a true circle whose radius comes
/// from a constant (never from layout width/height), and the
/// knob centre is pixel-snapped — resizing the window, font
/// scaling or wheeling can move the knob along the track but
/// can never stretch it into an ellipse or skew the track.
/// (rustyflie/rustyfiles source could not be located; this
/// follows the same fixed-geometry approach as the pill
/// switch knob in this file.)
#[allow(clippy::too_many_arguments)]
fn value_slider(
    ui: &mut Ui,
    pal: &theme::Palette,
    salt: &str,
    value: &mut i64,
    min: i64,
    max: i64,
    drag_step: i64,
    wheel_step: i64,
    unit: &str,
    width: f32,
    enabled: bool,
) -> bool {
    let total_w = width.min(ui.available_width()).max(0.0);
    let value_w = 76.0_f32.min(total_w * 0.3);
    // Disabled (2.9.29, font Auto on): greyed, no drag, no
    // wheel cell registered so the page still scrolls over it.
    let (rect, _) = ui.allocate_exact_size(Vec2::new(total_w, SEG_H), Sense::hover());
    // Hit area (2.10.64): 30 -> 44 tall (+-7y into row
    // spacing); x never grows -- pointer x maps to the
    // value, an x ring would jump to min/max. Disabled
    // stays hover-only so the page scrolls over it.
    let resp = ui.interact(
        anim::hit_rect(rect, Vec2::new(total_w, 44.0), (0.0, 7.0, 0.0, 7.0)),
        ui.id().with(("slider-hit", salt)),
        if enabled { Sense::click_and_drag() } else { Sense::hover() },
    );
    let knob_r = 9.0_f32;
    let track = Rect::from_min_max(
        Pos2::new(rect.left() + knob_r + 2.0, rect.center().y - 3.0),
        Pos2::new((rect.right() - value_w - knob_r - 6.0).max(rect.left() + knob_r + 2.0), rect.center().y + 3.0),
    );
    let mut changed = false;
    if enabled && (resp.dragged() || resp.clicked()) && track.width() > 0.0 {
        if let Some(pos) = resp.interact_pointer_pos() {
            let frac = ((pos.x - track.left()) / track.width()).clamp(0.0, 1.0);
            let raw = min as f32 + frac * (max - min) as f32;
            let stepped = (raw / drag_step as f32).round() as i64 * drag_step;
            let next = stepped.clamp(min, max);
            if next != *value {
                *value = next;
                changed = true;
            }
        }
    }
    // Hover wheel: numeric direction, up = increase.
    let steps = if enabled { -(wheel_steps(ui, rect, salt) as i64) } else { 0 };
    if steps != 0 {
        let next = (*value + steps * wheel_step).clamp(min, max);
        if next != *value {
            *value = next;
            changed = true;
        }
    }
    let painter = ui.painter_at(rect);
    painter.rect_filled(track, 3.0, pal.inset_bg);
    painter.rect_stroke(track, 3.0, egui::Stroke::new(1.0_f32, pal.border), egui::StrokeKind::Inside);
    let frac = if max > min {
        ((*value - min) as f32 / (max - min) as f32).clamp(0.0, 1.0)
    } else { 0.0 };
    let ppp = ui.ctx().pixels_per_point().max(0.5);
    let snap = |v: f32| (v * ppp).round() / ppp;
    let knob_c = Pos2::new(
        snap(track.left() + frac * track.width()),
        snap(rect.center().y),
    );
    if frac > 0.0 {
        let fill = Rect::from_min_max(track.min, Pos2::new(knob_c.x, track.bottom()));
        painter.rect_filled(fill, 3.0, if enabled { pal.accent } else { pal.muted });
    }
    painter.circle_filled(knob_c, knob_r, if enabled { Color32::WHITE } else { pal.hover_bg });
    painter.circle_stroke(
        knob_c,
        knob_r,
        egui::Stroke::new(if enabled && (resp.hovered() || resp.dragged()) { 2.0_f32 } else { 1.0_f32 },
            if enabled && (resp.hovered() || resp.dragged()) { pal.accent } else if enabled { pal.border } else { pal.muted }),
    );
    // Value pill at the right, fixed width so digits never
    // push the track around.
    let pill = Rect::from_min_size(
        Pos2::new(rect.right() - value_w, rect.top()),
        Vec2::new(value_w, SEG_H),
    );
    painter.rect_filled(pill, 8.0, pal.raised_bg);
    painter.rect_stroke(pill, 8.0, egui::Stroke::new(1.0_f32, pal.border), egui::StrokeKind::Inside);
    painter.text(
        pill.center(),
        egui::Align2::CENTER_CENTER,
        format!("{}{}", value, unit),
        egui::FontId::proportional(13.0),
        if enabled { pal.text } else { pal.muted },
    );
    if enabled {
        slider_drag_label(ui, pal, knob_c,
            &format!("{}{}", value, unit), &resp, false);
    }
    changed
}


/// Hue slider (2.9.29): custom accent colour. Rainbow track
/// (gradient segments from the same HSL the palette uses),
/// drag / click / hover-wheel (up = +1 degree... wheel step
/// 5), knob is a true circle, value pill shows degrees with
/// a colour swatch. Wraps at 0/360 like a colour wheel.
fn hue_slider(ui: &mut Ui, pal: &theme::Palette, hue: &mut i64, width: f32) -> bool {
    use hyperliquid_terminal::settings::{accent_rgb_for_hue, clamp_hue, hsl_to_rgb};
    let total_w = width.min(ui.available_width()).max(0.0);
    let value_w = 76.0_f32.min(total_w * 0.3);
    let (rect, _) = ui.allocate_exact_size(Vec2::new(total_w, SEG_H), Sense::hover());
    let resp = ui.interact(
        anim::hit_rect(rect, Vec2::new(total_w, 44.0), (0.0, 7.0, 0.0, 7.0)),
        ui.id().with("hue-slider-hit"),
        Sense::click_and_drag(),
    );
    let knob_r = 9.0_f32;
    let track = Rect::from_min_max(
        Pos2::new(rect.left() + knob_r + 2.0, rect.center().y - 5.0),
        Pos2::new((rect.right() - value_w - knob_r - 6.0).max(rect.left() + knob_r + 2.0), rect.center().y + 5.0),
    );
    let mut changed = false;
    if (resp.dragged() || resp.clicked()) && track.width() > 0.0 {
        if let Some(pos) = resp.interact_pointer_pos() {
            let frac = ((pos.x - track.left()) / track.width()).clamp(0.0, 1.0);
            let next = clamp_hue((frac * 359.0).round() as i64);
            if next != *hue { *hue = next; changed = true; }
        }
    }
    let steps = -(wheel_steps(ui, rect, "accent_hue") as i64);
    if steps != 0 {
        *hue = clamp_hue(*hue + steps * 5);
        changed = true;
    }
    let painter = ui.painter_at(rect);
    // Rainbow gradient: 72 segments, same S/L family as accent.
    // Rounded caps (2.9.44): square segment ends used to poke
    // out of the radius-5 track frame at both ends. Segments
    // now run only between the cap centres and each end is a
    // circle of track radius, so the rainbow is clipped to
    // exactly the rounded track shape.
    let segs = 72;
    let cap_r = track.height() / 2.0;
    let inner = Rect::from_min_max(
        Pos2::new(track.left() + cap_r, track.top()),
        Pos2::new((track.right() - cap_r).max(track.left() + cap_r), track.bottom()),
    );
    for i in 0..segs {
        let x0 = inner.left() + inner.width() * i as f32 / segs as f32;
        let x1 = inner.left() + inner.width() * (i + 1) as f32 / segs as f32;
        let rgb = hsl_to_rgb(i * 360 / segs, 0.65, 0.55);
        painter.rect_filled(
            Rect::from_min_max(Pos2::new(x0, track.top()), Pos2::new(x1 + 0.5, track.bottom())),
            0.0,
            Color32::from_rgb(rgb.0, rgb.1, rgb.2),
        );
    }
    let first = hsl_to_rgb(0, 0.65, 0.55);
    let last = hsl_to_rgb((segs - 1) * 360 / segs, 0.65, 0.55);
    painter.circle_filled(
        Pos2::new(track.left() + cap_r, track.center().y),
        cap_r,
        Color32::from_rgb(first.0, first.1, first.2),
    );
    painter.circle_filled(
        Pos2::new(track.right() - cap_r, track.center().y),
        cap_r,
        Color32::from_rgb(last.0, last.1, last.2),
    );
    painter.rect_stroke(track, 5.0, egui::Stroke::new(1.0_f32, pal.border), egui::StrokeKind::Inside);
    let frac = clamp_hue(*hue) as f32 / 359.0;
    let ppp = ui.ctx().pixels_per_point().max(0.5);
    let snap = |v: f32| (v * ppp).round() / ppp;
    let knob_c = Pos2::new(snap(track.left() + frac * track.width()), snap(rect.center().y));
    let rgb = accent_rgb_for_hue(*hue, pal.dark);
    let col = Color32::from_rgb(rgb.0, rgb.1, rgb.2);
    // Screenshot fake (2.10.18): HLTERMINAL_DRAG_LABEL=1
    // pins the drag value label on the hue knob.
    let fake = std::env::var("HLTERMINAL_DRAG_LABEL").as_deref() == Ok("1");
    painter.circle_filled(knob_c, knob_r, col);
    painter.circle_stroke(knob_c, knob_r, egui::Stroke::new(2.0_f32, Color32::WHITE));
    painter.circle_stroke(knob_c, knob_r + 1.0, egui::Stroke::new(1.0_f32, pal.border));
    // Value pill: swatch + degrees.
    let pill = Rect::from_min_size(Pos2::new(rect.right() - value_w, rect.top()), Vec2::new(value_w, SEG_H));
    painter.rect_filled(pill, 8.0, pal.raised_bg);
    painter.rect_stroke(pill, 8.0, egui::Stroke::new(1.0_f32, pal.border), egui::StrokeKind::Inside);
    painter.circle_filled(Pos2::new(pill.left() + 14.0, pill.center().y), 7.0, col);
    painter.text(
        Pos2::new(pill.center().x + 8.0, pill.center().y),
        egui::Align2::CENTER_CENTER,
        format!("{}°", clamp_hue(*hue)),
        egui::FontId::proportional(13.0),
        pal.text,
    );
    slider_drag_label(ui, pal, knob_c,
        &format!("{}°", clamp_hue(*hue)), &resp, fake);
    changed
}

/// Dropdown select (2.9.29, clock timezone): one full-width
/// button showing the current value; click opens the option
/// list under it (radius 8 grey frame, current = check +
/// accent), click an option to pick and close, click the
/// button again or outside to close. Hover + wheel moves
/// the selection clamped at both ends, like segmented.
fn dropdown(
    ui: &mut Ui,
    pal: &theme::Palette,
    salt: &str,
    current: &mut i32,
    options: &[(i32, &str)],
    width: f32,
) -> bool {
    let mut changed = false;
    let total_w = width.min(ui.available_width()).max(0.0);
    let open_id = ui.id().with(("dropdown-open", salt));
    let rect_id = ui.id().with(("dropdown-rect", salt));
    let mut open = ui.data(|d| d.get_temp::<bool>(open_id).unwrap_or(false));
    // Click outside last frame's button+list closes it.
    if open {
        let prev: Option<Rect> = ui.data(|d| d.get_temp(rect_id));
        let clicked_out = ui.ctx().input(|i| {
            i.pointer.primary_clicked()
                && i.pointer
                    .interact_pos()
                    .map(|pos| prev.map(|r| !r.contains(pos)).unwrap_or(false))
                    .unwrap_or(false)
        });
        if clicked_out {
            open = false;
        }
    }
    let (rect, _) = ui.allocate_exact_size(Vec2::new(total_w, SEG_H), Sense::hover());
    // Hit area (2.10.64): -7y up into row spacing, +3y
    // down only -- more would overlap the open list's
    // first option and toggle-close instead of picking.
    let hit = anim::hit_rect(rect, Vec2::new(total_w, 44.0), (0.0, 7.0, 0.0, 3.0));
    let resp = ui.interact(hit, ui.id().with(("dropdown-hit", salt)), Sense::click());
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 8.0, pal.raised_bg);
    painter.rect_stroke(rect, 8.0, egui::Stroke::new(1.0_f32,
        if open || resp.hovered() { pal.accent } else { pal.border }),
        egui::StrokeKind::Inside);
    let cur_label = options
        .iter()
        .find(|(v, _)| v == current)
        .map(|(_, l)| *l)
        .unwrap_or("");
    painter.text(
        Pos2::new(rect.left() + 12.0, rect.center().y),
        egui::Align2::LEFT_CENTER,
        cur_label,
        egui::FontId::proportional(13.0),
        pal.text,
    );
    // Chevron drawn, not a glyph (font coverage): down when
    // closed, up when open.
    let cx = rect.right() - 16.0;
    let cy = rect.center().y;
    let (y0, y1) = if open { (cy + 3.0, cy - 3.0) } else { (cy - 3.0, cy + 3.0) };
    let stroke = egui::Stroke::new(1.8_f32, pal.muted);
    painter.line_segment([Pos2::new(cx - 5.0, y0), Pos2::new(cx, y1)], stroke);
    painter.line_segment([Pos2::new(cx, y1), Pos2::new(cx + 5.0, y0)], stroke);
    if resp.clicked() {
        open = !open;
    }
    // Hover wheel on the button (settings direction, clamped).
    let steps = wheel_steps(ui, rect, salt);
    if steps != 0 && !options.is_empty() {
        let idx = options.iter().position(|(v, _)| v == current).unwrap_or(0);
        let next = (idx as i32 - steps).clamp(0, options.len() as i32 - 1) as usize;
        if options[next].0 != *current {
            *current = options[next].0;
            changed = true;
        }
    }
    let mut union = hit;
    if open {
        ui.add_space(4.0);
        // Entrance slide (2.10.5): list rises 6px into
        // place over 180ms, same language as header menu.
        let fx_id = ui.id().with(("dropdown-fx", salt));
        let now = ui.ctx().input(|i| i.time);
        let started: f64 = ui.data_mut(|d| {
            *d.get_temp_mut_or_insert_with(fx_id, || now)
        });
        let fx = crate::anim::entrance((now - started) as f32);
        if fx < 1.0 { ui.ctx().request_repaint(); }
        let fx_dy = -(1.0 - fx) * 6.0;
        // Same pixel-reverse geometry as header dropdown
        // (2.9.48): 32px rows inset 4, check +12, label +32.
        let list_h = 8.0 + 32.0 * options.len() as f32;
        let (list0, _) = ui.allocate_exact_size(Vec2::new(total_w, list_h), Sense::hover());
        let list = list0.translate(Vec2::new(0.0, fx_dy));
        let painter = ui.painter_at(list.expand(26.0));
        anim::soft_shadow(&painter, list, fx);
        painter.rect_filled(list, 8.0, pal.raised_bg);
        painter.rect_stroke(list, 8.0, egui::Stroke::new(1.0_f32, pal.border), egui::StrokeKind::Inside);
        for (i, (value, label)) in options.iter().enumerate() {
            let row_r = Rect::from_min_size(
                Pos2::new(list.left() + 4.0, list.top() + 4.0 + 32.0 * i as f32),
                Vec2::new(total_w - 8.0, 32.0),
            );
            let r = ui.interact(
                anim::hit_rect(row_r, Vec2::new(total_w, 32.0), (4.0, 0.0, 4.0, 0.0)),
                ui.id().with(("dropdown-opt", salt, i)),
                Sense::click(),
            );
            let active = *current == *value;
            // Staggered cascade + eased hover (2.10.19).
            let row_fx = anim::entrance_stagger((now - started) as f32, i);
            let ht = anim::hover_t(ui.ctx(), r.id.with("row-hover"), r.hovered());
            if ht > 0.01 {
                let c = pal.active_bg;
                painter.rect_filled(row_r, 6.0, Color32::from_rgba_unmultiplied(
                    c.r(), c.g(), c.b(), (255.0 * ht * row_fx) as u8));
            }
            let dx = -(1.0 - row_fx) * 6.0;
            if active {
                theme::draw_check(&painter,
                    Pos2::new(row_r.left() + 13.0 + dx, row_r.center().y),
                    pal.accent, pal.bg);
            }
            painter.text(
                Pos2::new(row_r.left() + 28.0 + dx, row_r.center().y),
                egui::Align2::LEFT_CENTER,
                *label,
                egui::FontId::proportional(13.0),
                if active { pal.accent } else { pal.text },
            );
            if r.clicked() {
                if !active {
                    *current = *value;
                    changed = true;
                }
                open = false;
            }
        }
        union = rect.union(list);
    }
    // Tooltip gate (2.10.30): while this dropdown list
    // is open, underlying tooltips are suppressed.
    set_settings_dropdown_open(ui.ctx(), salt, open);
    ui.data_mut(|d| {
        d.insert_temp(open_id, open);
        d.insert_temp(rect_id, union);
        if !open {
            d.remove::<f64>(ui.id().with(("dropdown-fx", salt)));
        }
    });
    changed
}

/// Group card with a title, containing setting rows. The card
/// stretches to the full available width (no fixed max width).
fn group(ui: &mut Ui, pal: &theme::Palette, title: &str, body: impl FnOnce(&mut Ui)) {
    let outer_w = ui.available_width().min(ui.clip_rect().width()).max(0.0);
    egui::Frame::none()
        .fill(pal.cell_bg)
        .stroke(egui::Stroke::new(1.0_f32, pal.border))
        .rounding(8.0)
        .inner_margin(egui::Margin::same(20))
        .show(ui, |ui| {
            // inner margin is 14 each side; pin content to fill
            // and cap it, so long labels/controls can never push
            // the card past the window edge at any DPI (2.9.6).
            let inner_w = (outer_w - 40.0).max(0.0);
            ui.set_width(inner_w);
            ui.set_max_width(inner_w);
            ui.label(RichText::new(title.to_uppercase()).size(12.0).strong().color(pal.muted));
            ui.add_space(10.0);
            body(ui);
        });
    ui.add_space(14.0);
}

/// Hold-to-act button (2.9.17 confirm; 2.10.62 visual
/// language press/agitate/release, NO progress fill):
/// only holding for HOLD_CONFIRM_SECS fires, a plain
/// click does nothing; fires once per press. Pressed
/// face + growing agitation while held, spring-back
/// pulse on fire / early release. Disabled = muted.
fn hold_action_button(
    ui: &mut Ui,
    pal: &theme::Palette,
    id_str: &str,
    label: &str,
    hint: &str,
    enabled: bool,
    accent_border: bool,
    width: f32,
) -> bool {
    let size = Vec2::new(width.max(0.0), 38.0);
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click_and_drag());
    let painter = ui.painter_at(rect);
    let now = ui.ctx().input(|i| i.time);
    let id = egui::Id::new(id_str);
    // (hold start, fired latch, release (at, from_frac))
    let mut state: (Option<f64>, bool, Option<(f64, f32)>) =
        ui.data(|d| d.get_temp(id).unwrap_or((None, false, None)));
    let mut fired = false;
    if enabled && resp.is_pointer_button_down_on() {
        let start = *state.0.get_or_insert(now);
        if hyperliquid_terminal::settings::hold_progress(start, now) >= 1.0 && !state.1 {
            fired = true;
            state.1 = true;
            state.2 = Some((now, 1.0));
        }
        ui.ctx().request_repaint();
    } else {
        if let Some(start) = state.0 {
            if !state.1 {
                state.2 = Some((
                    now,
                    hyperliquid_terminal::settings::hold_progress(start, now),
                ));
            }
        }
        state.0 = None;
        state.1 = false;
    }
    ui.data_mut(|d| d.insert_temp(id, state));
    let progress = state
        .0
        .map(|start| hyperliquid_terminal::settings::hold_progress(start, now))
        .unwrap_or(0.0);
    let mut release = state.2.and_then(|(at, from)| {
        let t = ((now - at) as f32)
            / hyperliquid_terminal::model::HOLD_RELEASE_SECS;
        if t < 1.0 { Some((t, from)) } else { None }
    });
    if release.is_some() {
        ui.ctx().request_repaint();
    }
    // Screenshot fakes (2.10.16/62): HLTERMINAL_HOLD_FRAC
    // pins the pressed/agitated state mid-hold;
    // HLTERMINAL_HOLD_RELEASE pins the release pop.
    let progress = match std::env::var("HLTERMINAL_HOLD_FRAC")
        .ok()
        .and_then(|v| v.parse::<f32>().ok())
    {
        Some(f) => f.clamp(0.0, 1.0),
        _ => progress,
    };
    if let Some(t) = std::env::var("HLTERMINAL_HOLD_RELEASE")
        .ok()
        .and_then(|v| v.parse::<f32>().ok())
    {
        release = Some((t.clamp(0.0, 1.0), 1.0));
    }
    anim::hold_surface(&painter, rect, progress, release, accent_border, pal);
    ui.data_mut(|d| d.insert_temp(egui::Id::new(format!("{id_str}-rect")), rect));
    let color = if enabled { pal.text } else { pal.muted };
    painter.text(
        Pos2::new(rect.center().x, rect.center().y - 7.0),
        egui::Align2::CENTER_CENTER,
        label,
        egui::FontId::proportional(14.0),
        color,
    );
    painter.text(
        Pos2::new(rect.center().x, rect.center().y + 9.0),
        egui::Align2::CENTER_CENTER,
        hint,
        egui::FontId::proportional(10.5),
        pal.muted,
    );
    fired
}

/// Returns (edited, confirmed, action). Edits go into the
/// draft `s` and apply immediately (2.10.23); `confirmed`
/// is always false (kept for the caller's shape). There is
/// no bottom Back/Restore/Applied button row (2.10.26,
/// Yip: 移除按鈕) -- leave via sidebar/Tab/F1-F5/Esc.
pub fn draw(
    ui: &mut Ui,
    applied: &Settings,
    s: &mut Settings,
    texts: &T,
    db_path: &str,
    db_rows: i64,
    db_size: u64,
    maint: &DbMaintStatus,
    monitors: &[(String, String)],
) -> (bool, bool, SettingsAction) {
    // Hermes-style centred narrow column (2.9.39, layout
    // adapted from fathah/hermes-desktop settings, MIT — see
    // NOTICE.md): the whole settings page — title, group
    // cards, bottom action row — sits in one centred column
    // capped at 920pt (their settings modal caps at 1000px
    // with 32px container padding), instead of stretching
    // across a wide window. Card groups with small uppercase
    // section titles, rows are left label/hint + right
    // control with a divider between rows.
    let avail_rect = ui.available_rect_before_wrap();
    let col_w = avail_rect.width().min(920.0);
    let col_rect = Rect::from_min_size(
        Pos2::new(
            avail_rect.left() + (avail_rect.width() - col_w) / 2.0,
            avail_rect.top(),
        ),
        Vec2::new(col_w, avail_rect.height()),
    );
    let mut out = (false, false, SettingsAction::None);
    ui.allocate_ui_at_rect(col_rect, |ui| {
        ui.set_width(col_w);
        ui.set_max_width(col_w);
        out = draw_column(ui, applied, s, texts, db_path, db_rows, db_size, maint, monitors);
    });
    out
}

fn draw_column(
    ui: &mut Ui,
    _applied: &Settings,
    s: &mut Settings,
    texts: &T,
    db_path: &str,
    db_rows: i64,
    db_size: u64,
    maint: &DbMaintStatus,
    monitors: &[(String, String)],
) -> (bool, bool, SettingsAction) {
    let mut changed = false;
    let mut action = SettingsAction::None;
    let pal = theme::palette(theme::resolve_dark(s.theme), s.accent_hue); // draft = live preview (2.9.27)
    // 2.9.39: no cell hover wheel; the wheel scrolls the
    // settings page normally over every cell.
    // Fixed title (not scrolled). No bottom button row
    // (2.10.26, Yip: 移除按鈕): immediate apply (2.10.23)
    // made Back/Restore/Applied-status redundant --
    // edits save on edit, leaving is sidebar/Tab/F1-F5/Esc.
    // The cards scroll through the full remaining height.
    let confirmed = false;
    ui.heading(texts.settings);
    ui.label(
        RichText::new(format!(
            "Hyperliquid Terminal v{}",
            env!("CARGO_PKG_VERSION")
        ))
        .small()
        .weak(),
    );
    ui.add_space(8.0);
    let scroll_h = ui.available_height().max(120.0);
    // Preview hook (2.10.50): HLTERMINAL_SETTINGS_SCROLL=px
    // pins the initial scroll offset so the Data section
    // can be photographed; unset in normal use.
    let scroll_offset = crate::util::env_override("SETTINGS_SCROLL")
        .and_then(|v| v.parse::<f32>().ok())
        .unwrap_or(0.0);
    egui::ScrollArea::vertical()
        .max_height(scroll_h)
        .auto_shrink([false, false])
        .vertical_scroll_offset(scroll_offset)
        .show(ui, |ui| {
        // Full content width minus scrollbar + safety margin
        // (2.9.6): raw available width put cards/toggles under
        // the scrollbar and past the right edge on Win11 DPI
        // scaling; reserve generously, controls size from this.
        // 18pt reserve (2.9.42): scrollbar sits just right
        // of the card instead of floating detached.
        let w = (ui.available_width() - 18.0).max(0.0);
        ui.set_width(w);
        ui.set_max_width(w);

        // ---- Appearance ----
        group(ui, &pal, texts.group_appearance, |ui| {
            row(ui, texts.language, texts.desc_language, |ui, w| {
                if segmented(ui, &pal, "lang", &mut s.lang, &[(Lang::Zh, "中文"), (Lang::En, "English")], w) {
                    changed = true;
                }
            });
            row(ui, texts.theme, texts.desc_theme, |ui, w| {
                if segmented_theme(
                    ui,
                    &pal,
                    &mut s.theme,
                    &[
                        (ThemeMode::Light, texts.light),
                        (ThemeMode::Dark, texts.dark),
                        (ThemeMode::System, texts.system),
                    ],
                    w,
                ) {
                    changed = true;
                }
            });
            row(ui, texts.accent, texts.desc_accent, |ui, w| {
                // 2.9.29: hue slider custom colour, live preview.
                if hue_slider(ui, &pal, &mut s.accent_hue, w) {
                    s.accent = hyperliquid_terminal::settings::AccentColor::nearest_hue(s.accent_hue);
                    changed = true;
                }
            });
            row(ui, texts.font_size, texts.desc_font, |ui, w| {
                // 2.9.29: Auto toggle + custom percent slider.
                // Auto on = slider greyed and inert; off = the
                // slider sets the size (80-140%).
                let mut font_changed = false;
                // Exact-width row (2.9.34): label left, toggle
                // right edge flush with every other control's
                // right edge — one straight line down the page.
                let (frow, _) = ui.allocate_exact_size(Vec2::new(w, 28.0), Sense::hover());
                ui.painter_at(frow).text(
                    Pos2::new(frow.left(), frow.center().y),
                    egui::Align2::LEFT_CENTER,
                    texts.font_auto,
                    egui::FontId::proportional(13.0),
                    pal.text,
                );
                let trect = Rect::from_min_size(
                    Pos2::new(frow.right() - 52.0, frow.top()),
                    Vec2::new(52.0, 28.0),
                );
                let mut tchanged = false;
                ui.allocate_ui_at_rect(trect, |ui| {
                    tchanged = switch_inner(ui, &pal, "font_auto", &mut s.font_auto, 52.0);
                });
                if tchanged {
                    font_changed = true;
                }
                ui.add_space(6.0);
                let mut pct = s.font_custom_pct;
                if value_slider(ui, &pal, "font_pct", &mut pct, 80, 140, 5, 5, "%", w, !s.font_auto) {
                    s.font_custom_pct = pct;
                    font_changed = true;
                }
                if font_changed {
                    s.sync_font_tier();
                    changed = true;
                }
            });
            row(ui, texts.ticker, texts.desc_ticker, |ui, w| {
                if switch(ui, &pal, "ticker_enabled", &mut s.ticker_enabled, w) {
                    changed = true;
                }
            });
            row(ui,
                if s.lang == Lang::Zh { "跑馬燈懸停卡" } else { "Ticker hover card" },
                if s.lang == Lang::Zh { "鼠標擺上跑馬燈顯示迷你蠟燭、異動同排名" }
                else { "Hover ticker: mini candle, anomaly, rank" },
                |ui, w| {
                if switch(ui, &pal, "ticker_hover_card", &mut s.ticker_hover_card, w) {
                    changed = true;
                }
            });
            row(ui, texts.shortcut_hints, texts.desc_shortcut_hints, |ui, w| {
                if switch(ui, &pal, "show_shortcut_hints", &mut s.show_shortcut_hints, w) {
                    changed = true;
                }
            });
            row(ui, texts.clock, texts.desc_clock, |ui, w| {
                if switch(ui, &pal, "show_clock", &mut s.show_clock, w) {
                    changed = true;
                }
            });
            row(ui, texts.clock_tz, texts.desc_clock_tz, |ui, w| {
                // -9999 sentinel = system local time.
                let mut tz = s.clock_tz_min.unwrap_or(-9999);
                let opts: Vec<(i32, &str)> = if s.lang == Lang::Zh {
                    vec![(-9999, "本地時間"), (480, "香港 UTC+8"), (540, "東京 UTC+9"), (0, "UTC"), (-300, "紐約 UTC-5")]
                } else {
                    vec![(-9999, "Local time"), (480, "Hong Kong UTC+8"), (540, "Tokyo UTC+9"), (0, "UTC"), (-300, "New York UTC-5")]
                };
                // 2.9.29: dropdown select, not segmented.
                if dropdown(ui, &pal, "clock_tz", &mut tz, &opts, w) {
                    s.clock_tz_min = if tz == -9999 { None } else { Some(tz) };
                    changed = true;
                }
            });
            row(ui, texts.ticker_speed, texts.desc_ticker_speed, |ui, w| {
                // 2.9.29: slider-only custom speed (presets gone).
                let mut speed = s.ticker_speed as i64;
                if value_slider(ui, &pal, "ticker_speed", &mut speed, 10, 240, 5, 10, " px/s", w, true) {
                    s.ticker_speed = speed as u64;
                    changed = true;
                }
            });
        });

        // ---- Chart ----
        group(ui, &pal, texts.group_chart, |ui| {
            row(ui, texts.default_scope, texts.desc_scope, |ui, w| {
                let opts: Vec<(i32, &str)> = vec![(0, "1 HL"), (1, "2 Crypto"), (2, "3 xyz")];
                let mut idx = Scope::ALL.iter().position(|sc| *sc == s.default_scope).unwrap_or(0) as i32;
                if dropdown(ui, &pal, "scope", &mut idx, &opts, w) {
                    s.default_scope = Scope::ALL[idx.clamp(0, 2) as usize];
                    changed = true;
                }
            });
            row(ui, texts.default_tf, texts.desc_tf, |ui, w| {
                let opts: Vec<(i32, &str)> =
                    TIMEFRAMES.iter().enumerate().map(|(i, tf)| (i as i32, *tf)).collect();
                let mut idx = TIMEFRAMES.iter().position(|tf| *tf == s.default_tf).unwrap_or(3) as i32;
                if dropdown(ui, &pal, "tf", &mut idx, &opts, w) {
                    s.default_tf = TIMEFRAMES[idx.clamp(0, TIMEFRAMES.len() as i32 - 1) as usize].to_string();
                    changed = true;
                }
            });
            // 2.9.13: wall columns preset removed — always auto by window width.
            row(ui, texts.points, texts.desc_points, |ui, w| {
                // Slider only 60-180 (2.9.29 unification).
                let mut pts = s.points as i64;
                if value_slider(ui, &pal, "points-slider", &mut pts, 60, 180, 1, 10, "", w, true) {
                    s.points = pts as usize;
                    changed = true;
                }
            });
            ui.label(RichText::new(texts.points_hint).small().weak());
            ui.add_space(10.0);
            row(ui, texts.show_volume, texts.desc_volume, |ui, w| {
                if switch(ui, &pal, "show_volume", &mut s.show_volume, w) {
                    changed = true;
                }
            });
            row(ui, texts.volume_color, texts.desc_volume_color, |ui, w| {
                use hyperliquid_terminal::settings::VolumeColor;
                let labels: [&str; 3] = if s.lang == Lang::Zh {
                    ["跟紅綠", "跟紅藍", "跟主題色"]
                } else {
                    ["Red / green", "Red / blue", "Theme accent"]
                };
                let opts: Vec<(i32, &str)> =
                    labels.iter().enumerate().map(|(i, l)| (i as i32, *l)).collect();
                let mut idx = VolumeColor::ALL.iter().position(|v| *v == s.volume_color).unwrap_or(0) as i32;
                if dropdown(ui, &pal, "volume_color", &mut idx, &opts, w) {
                    s.volume_color = VolumeColor::ALL[idx.clamp(0, 2) as usize];
                    changed = true;
                }
            });
        });

        // ---- Data ----
        group(ui, &pal, texts.group_data, |ui| {
            row(ui, texts.refresh_secs, texts.desc_refresh, |ui, w| {
                // Slider only (2.9.29 unification).
                let mut secs = s.refresh_secs as i64;
                if value_slider(ui, &pal, "refresh_secs", &mut secs, 5, 300, 5, 5, texts.seconds_unit, w, true) {
                    s.refresh_secs = secs as u64;
                    changed = true;
                }
            });
            row(ui, texts.retention_days, texts.desc_retention, |ui, w| {
                let (l30, l90, l180, linf) = if s.lang == Lang::Zh {
                    ("30 日", "90 日", "180 日", "無限")
                } else {
                    ("30 days", "90 days", "180 days", "Unlimited")
                };
                let opts: Vec<(i32, &str)> = vec![(30, l30), (90, l90), (180, l180), (0, linf)];
                if ![30, 90, 180, 0].contains(&s.retention_days) {
                    s.retention_days = if s.retention_days < 60 { 30 } else if s.retention_days < 135 { 90 } else { 180 };
                }
                let mut days = s.retention_days as i32;
                if dropdown(ui, &pal, "retention", &mut days, &opts, w) {
                    s.retention_days = days as i64;
                    changed = true;
                }
            });
            row(ui, texts.db_cap, texts.desc_db_cap, |ui, w| {
                // Discrete choices -> dropdown (2.10.50,
                // Yip: 300mb / 500mb / 1gb), immediate
                // apply like every settings edit; the
                // caller wakes background slimming.
                let opts: Vec<(i32, &str)> =
                    vec![(300, "300 MB"), (500, "500 MB"), (1024, "1 GB")];
                let mut cap = hyperliquid_terminal::settings::normalize_db_cap_mb(s.db_cap_mb) as i32;
                if dropdown(ui, &pal, "db_cap", &mut cap, &opts, w) {
                    s.db_cap_mb = cap as i64;
                    changed = true;
                }
            });
            row(ui, texts.db_slow, texts.desc_db_slow, |ui, w| {
                // DB slow mode (2.10.60): a plain toggle
                // in the four-control language, right-
                // aligned like every switch; immediate
                // apply + DB persist via the page glue.
                if switch(ui, &pal, "db_slow_mode", &mut s.db_slow_mode, w) {
                    changed = true;
                }
            });
            ui.separator();
            ui.add_space(6.0);
            ui.label(RichText::new(texts.db_note).small().weak());
            ui.add(
                egui::Label::new(format!("{}: {}", texts.db_path, db_path))
                    .truncate(),
            )
            .hover_text(db_path);
            // DB usage (2.9.19): rows + on-disk size (incl. WAL).
            let rows_fmt = if db_rows < 0 {
                "\u{2026}".to_string() // background count pending
            } else {
                let raw = db_rows.to_string();
                let mut out = String::new();
                for (i, c) in raw.chars().enumerate() {
                    if i > 0 && (raw.len() - i) % 3 == 0 { out.push(','); }
                    out.push(c);
                }
                out
            };
            let size_fmt = if db_size >= 1_073_741_824 {
                format!("{:.2} GB", db_size as f64 / 1_073_741_824.0)
            } else if db_size >= 1_048_576 {
                format!("{:.1} MB", db_size as f64 / 1_048_576.0)
            } else {
                format!("{:.0} KB", db_size as f64 / 1024.0)
            };
            ui.label(format!("{}: {}", texts.db_rows, rows_fmt));
            // Size vs cap (2.10.50): never silent about
            // an over-cap file -- the line itself shows
            // both numbers, and a status line below says
            // what the background thread is doing.
            let cap_mb = hyperliquid_terminal::settings::normalize_db_cap_mb(s.db_cap_mb);
            let cap_fmt = if cap_mb >= 1024 { "1 GB".to_string() } else { format!("{cap_mb} MB") };
            let cap_bytes = (cap_mb as u64) * 1024 * 1024;
            let over = db_size > cap_bytes || maint.over_cap;
            let size_line = format!(
                "{}: {} / {} {}",
                texts.db_size, size_fmt, texts.db_cap_label, cap_fmt
            );
            if over {
                ui.label(RichText::new(size_line).color(pal.down));
            } else {
                ui.label(size_line);
            }
            let fmt_rows = |n: usize| {
                let raw = n.to_string();
                let mut out = String::new();
                for (i, c) in raw.chars().enumerate() {
                    if i > 0 && (raw.len() - i) % 3 == 0 { out.push(','); }
                    out.push(c);
                }
                out
            };
            match maint.state {
                DbMaintState::Slimming => {
                    let msg = if s.lang == Lang::Zh {
                        format!("{}（已刪 {} 支最舊蠟燭）", texts.db_over, fmt_rows(maint.done_rows))
                    } else {
                        format!("{} ({} oldest candles deleted)", texts.db_over, fmt_rows(maint.done_rows))
                    };
                    ui.label(RichText::new(msg).small().color(pal.accent));
                }
                DbMaintState::Clearing => {
                    let msg = if maint.total_rows > 0 {
                        if s.lang == Lang::Zh {
                            format!("{}：已刪 {} / {} 支蠟燭，畫面照常", texts.db_clearing, fmt_rows(maint.done_rows), fmt_rows(maint.total_rows))
                        } else {
                            format!("{}: {} / {} candles deleted, UI stays live", texts.db_clearing, fmt_rows(maint.done_rows), fmt_rows(maint.total_rows))
                        }
                    } else if s.lang == Lang::Zh {
                        format!("{}：回收空間中，畫面照常", texts.db_clearing)
                    } else {
                        format!("{}: reclaiming space, UI stays live", texts.db_clearing)
                    };
                    ui.label(RichText::new(msg).small().color(pal.accent));
                }
                DbMaintState::Idle if over => {
                    let msg = if maint.floor_reached {
                        if s.lang == Lang::Zh {
                            "超過上限：已刪至保護下限（每系列最新 300 支保留），揀大啲上限先再瘦".to_string()
                        } else {
                            "Over cap: protected floor reached (newest 300 per series kept); pick a larger cap to slim further".to_string()
                        }
                    } else {
                        texts.db_over.to_string()
                    };
                    ui.label(RichText::new(msg).small().color(pal.down));
                }
                DbMaintState::Idle => {}
            }
            // Maintenance progress bar (2.10.50): slim/
            // clear are >3s background jobs, so they get
            // a real progress surface (Libraries.dev
            // placement: >3s = progress, not decoration).
            // Width eases toward the true fraction --
            // never a fake number: clearing is done/total
            // rows, slimming is cap/current size closing
            // on 1. No beam stacked on top.
            if maint.state != DbMaintState::Idle {
                let frac = match maint.state {
                    DbMaintState::Clearing if maint.total_rows > 0 => {
                        maint.done_rows as f32 / maint.total_rows as f32
                    }
                    DbMaintState::Slimming if db_size > 0 => {
                        cap_bytes as f32 / db_size as f32
                    }
                    _ => 0.0,
                }
                .clamp(0.0, 1.0);
                let shown = ui.ctx().animate_value_with_time(
                    egui::Id::new("db_maint_progress"),
                    frac,
                    0.35,
                );
                let (bar, _) = ui.allocate_exact_size(
                    egui::Vec2::new(ui.available_width().min(420.0), 6.0),
                    egui::Sense::hover(),
                );
                let painter = ui.painter_at(bar);
                painter.rect_filled(bar, 3.0, pal.cell_bg);
                if shown > 0.005 {
                    let fill = egui::Rect::from_min_size(
                        bar.min,
                        egui::Vec2::new(bar.width() * shown, bar.height()),
                    );
                    painter.rect_filled(fill, 3.0, pal.accent);
                }
                ui.ctx().request_repaint_after(std::time::Duration::from_millis(250));
                ui.add_space(4.0);
            }
            ui.add_space(10.0);
            row(ui, texts.clear_data, texts.desc_clear, |ui, w| {
                // Hold to confirm (2.9.29): destructive action
                // uses the hold language; a plain click does
                // nothing.
                let hint = if s.lang == Lang::Zh { "長按清除，唔可以復原" } else { "Hold to clear; cannot undo" };
                if hold_action_button(ui, &pal, "settings-hold-clear", texts.clear_data, hint, true, false, w) {
                    action = SettingsAction::ClearData;
                }
            });
            row(ui, texts.export_csv, texts.desc_export, |ui, w| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 0.0;
                    if ui
                        .add_sized([w, SEG_H], egui::Button::new(texts.export_csv))
                        .clicked()
                    {
                        action = SettingsAction::ExportCsv;
                    }
                });
            });
        });

        // ---- System ----
        group(ui, &pal, texts.group_system, |ui| {
            row(ui, texts.always_on_top, texts.desc_on_top, |ui, w| {
                if switch(ui, &pal, "always_on_top", &mut s.always_on_top, w) {
                    changed = true;
                }
            });
            row(ui, texts.start_maximized, texts.desc_maximized, |ui, w| {
                if switch(ui, &pal, "start_maximized", &mut s.start_maximized, w) {
                    changed = true;
                }
            });
            // Dock monitor + anchor (2.9.44): monitors are read
            // live by the caller; dropdowns like every other
            // multi-choice setting.
            row(ui, texts.dock_monitor, texts.desc_dock_monitor, |ui, w| {
                let opts: Vec<(i32, &str)> = monitors
                    .iter()
                    .enumerate()
                    .map(|(i, (_, label))| (i as i32, label.as_str()))
                    .collect();
                let mut idx = monitors
                    .iter()
                    .position(|(key, _)| *key == s.dock_monitor)
                    .unwrap_or_else(|| monitors.len().saturating_sub(1))
                    as i32;
                if !opts.is_empty() && dropdown(ui, &pal, "dock_monitor", &mut idx, &opts, w) {
                    if let Some((key, _)) = monitors.get(idx.clamp(0, monitors.len() as i32 - 1) as usize) {
                        s.dock_monitor = key.clone();
                        changed = true;
                    }
                }
            });
            row(ui, texts.dock_anchor, texts.desc_dock_anchor, |ui, w| {
                // Right side only (2.10.2): top-right /
                // bottom-right, pixel reverse-derived from
                // the chosen monitor's work-area right edge.
                let labels: [(i32, &str); 2] = if s.lang == Lang::Zh {
                    [(2, "右上"), (5, "右下")]
                } else {
                    [(2, "Top-right"), (5, "Bottom-right")]
                };
                let mut idx = hyperliquid_terminal::settings::normalize_dock_anchor(s.dock_anchor) as i32;
                if dropdown(ui, &pal, "dock_anchor", &mut idx, &labels, w) {
                    s.dock_anchor = hyperliquid_terminal::settings::normalize_dock_anchor(idx as i64);
                    changed = true;
                }
            });
        });
        // Bottom breathing room: last card never touches / hides
        // under the status bar when scrolled to the end.
        ui.add_space(16.0);
    });
    (changed, confirmed, action)
}
