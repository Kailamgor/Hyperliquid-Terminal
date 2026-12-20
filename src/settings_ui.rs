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
use crate::theme;
use egui::{Color32, Pos2, Rect, RichText, Sense, Ui, Vec2};
use hyperliquid_terminal::model::{Scope, TIMEFRAMES};
use hyperliquid_terminal::settings::{
    AccentColor, FontSize, Lang, Settings, ThemeMode, POINT_CHOICES,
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

/// One settings row: label + description left (~40%), control right
/// (~60%, right-aligned to the card edge). The control closure gets
/// the exact control-column width so segmented controls can fill it.
/// Narrow windows stack label above a full-width control.
fn row<R>(
    ui: &mut Ui,
    label: &str,
    desc: &str,
    control: impl FnOnce(&mut Ui, f32) -> R,
) -> R {
    // Clamp to the clip rect too: at high DPI / large font the
    // available width can over-report vs the visible card (2.9.6).
    let total = ui.available_width().min(ui.clip_rect().width()).max(0.0);
    let out = if total < STACK_BELOW {
        ui.label(RichText::new(label).strong());
        ui.label(RichText::new(desc).small().weak());
        ui.add_space(6.0);
        control(ui, total)
    } else {
        let label_w = (total * 0.40).min(460.0);
        let control_w = (total - label_w - 12.0).max(0.0);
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
            ui.add_space(12.0);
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
    ui.add_space(10.0);
    out
}

/// Hover wheel for a settings cell (2.9.16): every settings
/// control adjusts on hover + wheel. Returns signed steps
/// (2.9.22 reversed per owner: wheel up = -, down = +, one
/// notch = one step, every settings cell consistent) and eats the
/// scroll delta so the settings page does not scroll while
/// hovering a cell; off the cells the page scrolls as usual.
/// Each cell rect is registered (2.9.17) so `draw` can disable
/// the whole-page ScrollArea while the pointer is over a cell
/// — eating the delta here was too late, the ScrollArea had
/// already consumed it and the whole menu scrolled.
fn wheel_steps(ui: &Ui, rect: Rect, salt: &str) -> i32 {
    ui.ctx().data_mut(|d| {
        let id = egui::Id::new("settings-cell-rects");
        let mut rects: Vec<Rect> = d.get_temp(id).unwrap_or_default();
        rects.push(rect);
        d.insert_temp(id, rects);
    });
    let hovered = ui
        .ctx()
        .input(|i| i.pointer.hover_pos())
        .map(|pos| rect.contains(pos))
        .unwrap_or(false);
    if !hovered {
        return 0;
    }
    let raw_y = ui.ctx().input(|i| i.raw_scroll_delta.y);
    if raw_y == 0.0 {
        return 0;
    }
    ui.ctx().input_mut(|i| {
        i.raw_scroll_delta = Vec2::ZERO;
        i.smooth_scroll_delta = Vec2::ZERO;
    });
    let acc_id = ui.id().with(("cell-wheel", salt));
    let mut acc = ui.data(|d| d.get_temp::<f32>(acc_id).unwrap_or(0.0));
    acc -= raw_y; // 2.9.22: settings wheel direction reversed
    let steps = (acc / 40.0).trunc() as i32;
    if steps != 0 {
        acc -= steps as f32 * 40.0;
    }
    ui.data_mut(|d| d.insert_temp(acc_id, acc));
    steps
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
    // track
    painter.rect_filled(rect, 8.0, pal.hover_bg);
    painter.rect_stroke(rect, 8.0, egui::Stroke::new(1.0_f32, pal.border), egui::StrokeKind::Inside);
    for (i, (value, label)) in options.iter().enumerate() {
        let seg = Rect::from_min_size(
            Pos2::new(rect.left() + seg_w * i as f32, rect.top()),
            Vec2::new(seg_w, SEG_H),
        );
        let resp = ui.interact(seg, ui.id().with(("seg", salt, i, label)), Sense::click());
        let active = *current == *value;
        if active {
            painter.rect_filled(seg.shrink(2.0), 6.0, pal.accent);
        } else if resp.hovered() {
            painter.rect_filled(seg.shrink(2.0), 6.0, pal.active_bg);
        }
        let color = if active {
            if pal.dark { Color32::from_rgb(6, 24, 22) } else { Color32::WHITE }
        } else {
            pal.text
        };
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
    painter.rect_filled(rect, 8.0, pal.hover_bg);
    painter.rect_stroke(rect, 8.0, egui::Stroke::new(1.0_f32, pal.border), egui::StrokeKind::Inside);
    for (i, (value, label)) in options.iter().enumerate() {
        let seg = Rect::from_min_size(
            Pos2::new(rect.left() + seg_w * i as f32, rect.top()),
            Vec2::new(seg_w, h),
        );
        let resp = ui.interact(seg, ui.id().with(("seg", "theme", i, label)), Sense::click());
        let active = *current == *value;
        let seg_bg = if active {
            painter.rect_filled(seg.shrink(2.0), 6.0, pal.accent);
            pal.accent
        } else if resp.hovered() {
            painter.rect_filled(seg.shrink(2.0), 6.0, pal.active_bg);
            pal.active_bg
        } else {
            pal.hover_bg
        };
        let color = if active {
            if pal.dark { Color32::from_rgb(6, 24, 22) } else { Color32::WHITE }
        } else {
            pal.text
        };
        // Icon only (no text label), bigger, tooltip explains.
        theme::draw_theme_icon(&painter, *value, seg.center(), 17.0, color, seg_bg);
        let resp = resp.on_hover_text(*label);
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

/// Accent colour picker: row of colour dots, active one ringed.
/// Hover shows the colour name. Returns true if changed.
fn accent_dots(
    ui: &mut Ui,
    pal: &theme::Palette,
    current: &mut AccentColor,
    lang: Lang,
    width: f32,
) -> bool {
    let names_zh = ["綠", "藍", "紫", "橙", "粉紅", "青", "金黃"];
    let names_en = ["Green", "Blue", "Purple", "Orange", "Pink", "Cyan", "Gold"];
    let names = if lang == Lang::Zh { names_zh } else { names_en };
    let mut changed = false;
    let n = AccentColor::ALL.len() as f32;
    // Clamp to the real available width FIRST, then size slots
    // from it (2.9.7): sizing from the unclamped column width
    // pushed the row past the card edge on narrow/DPI-scaled
    // windows and the rightmost dot + selection ring clipped.
    let width = width.min(ui.available_width()).max(0.0);
    // Reserve ring margin both sides so the active ring
    // (r 13 + 4 + stroke) always fits inside the rect.
    // Dots share the whole control column equally (2.9.16),
    // each centred in its slot; ring fits inside the slot.
    let slot = width / n;
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, 36.0), Sense::hover());
    let painter = ui.painter_at(rect);
    let start_x = rect.left();
    for (i, accent) in AccentColor::ALL.iter().enumerate() {
        let center = Pos2::new(start_x + slot * (i as f32 + 0.5), rect.center().y);
        let hit = Rect::from_center_size(center, Vec2::new(slot, 36.0));
        let resp = ui
            .interact(hit, ui.id().with(("accent", i)), Sense::click())
            .on_hover_text(names[i]);
        let (dark_rgb, light_rgb) = accent.rgb();
        let rgb = if pal.dark { dark_rgb } else { light_rgb };
        let col = Color32::from_rgb(rgb.0, rgb.1, rgb.2);
        let active = *current == *accent;
        let r = if resp.hovered() || active { 13.0 } else { 11.0 };
        painter.circle_filled(center, r, col);
        painter.circle_stroke(center, r, egui::Stroke::new(1.0_f32, pal.border));
        if active {
            // ring around the active dot
            painter.circle_stroke(center, r + 4.0, egui::Stroke::new(2.0_f32, pal.text));
        }
        if resp.clicked() && !active {
            *current = *accent;
            changed = true;
        }
    }
    let steps = wheel_steps(ui, rect, "accent");
    if steps != 0 {
        let idx = AccentColor::ALL.iter().position(|a| a == current).unwrap_or(0);
        let next = (idx as i32 - steps).clamp(0, AccentColor::ALL.len() as i32 - 1) as usize; // 2.9.17 ends stop
        if AccentColor::ALL[next] != *current {
            *current = AccentColor::ALL[next];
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

fn switch_inner(ui: &mut Ui, pal: &theme::Palette, salt: &str, on: &mut bool, width: f32) -> bool {
    let size = Vec2::new(width, SEG_H);
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    if resp.clicked() {
        *on = !*on;
    }
    let painter = ui.painter_at(rect);
    let track = if *on { pal.accent } else { pal.hover_bg };
    painter.rect_filled(rect, 15.0, track);
    painter.rect_stroke(rect, 15.0, egui::Stroke::new(1.0_f32, pal.border), egui::StrokeKind::Inside);
    // knob slides with a short animation
    let t = ui.ctx().animate_value_with_time(
        ui.id().with(("switch-t", salt)),
        if *on { 1.0 } else { 0.0 },
        0.12,
    );
    // Knob is a true circle (2.9.3): radius from track height
    // only, centre pixel-snapped, never stretched by layout.
    let knob_r = (rect.height() / 2.0 - 3.0).max(4.0);
    let travel = (rect.width() - 2.0 * (knob_r + 3.0)).max(0.0);
    let ppp = ui.ctx().pixels_per_point().max(0.5);
    let snap = |v: f32| (v * ppp).round() / ppp;
    let knob_c = Pos2::new(
        snap(rect.left() + knob_r + 3.0 + t.clamp(0.0, 1.0) * travel),
        snap(rect.center().y),
    );
    painter.circle_filled(knob_c, knob_r, Color32::WHITE);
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

/// Preset buttons + custom value (2.9.16): preset segments and
/// a final custom segment share the whole control width; the
/// custom segment shows the current value when it is not a
/// preset. Hovering anywhere on the control and wheeling
/// adjusts the value by `step` (wheel up = -, down = +),
/// clamped to min..=max. Clicking a preset sets it exactly.
#[allow(clippy::too_many_arguments)]
fn preset_wheel(
    ui: &mut Ui,
    pal: &theme::Palette,
    salt: &str,
    value: &mut i64,
    presets: &[i64],
    min: i64,
    max: i64,
    step: i64,
    unit: &str,
    custom_label: &str,
    width: f32,
) -> bool {
    let mut changed = false;
    let total_w = width.min(ui.available_width()).max(0.0);
    let n = presets.len() + 1;
    // Gap between the fixed preset blocks and the custom
    // block (2.9.17, user-set): custom stands apart visually.
    const CUSTOM_GAP: f32 = 10.0;
    let seg_w = ((total_w - CUSTOM_GAP) / n as f32).max(0.0);
    let (rect, _resp) = ui.allocate_exact_size(Vec2::new(total_w, SEG_H), Sense::hover());
    let painter = ui.painter_at(rect);
    // Two tracks: presets together, custom separated by the gap.
    let preset_track = Rect::from_min_size(
        rect.min,
        Vec2::new(seg_w * presets.len() as f32, SEG_H),
    );
    let custom_track = Rect::from_min_size(
        Pos2::new(rect.left() + seg_w * presets.len() as f32 + CUSTOM_GAP, rect.top()),
        Vec2::new(seg_w, SEG_H),
    );
    for track in [preset_track, custom_track] {
        painter.rect_filled(track, 8.0, pal.hover_bg);
        painter.rect_stroke(track, 8.0, egui::Stroke::new(1.0_f32, pal.border), egui::StrokeKind::Inside);
    }
    let is_preset = presets.contains(value);
    for i in 0..n {
        let x = if i < presets.len() {
            rect.left() + seg_w * i as f32
        } else {
            custom_track.left()
        };
        let seg = Rect::from_min_size(Pos2::new(x, rect.top()), Vec2::new(seg_w, SEG_H));
        let seg_resp = ui.interact(seg, ui.id().with(("preset", salt, i)), Sense::click());
        let active = if i < presets.len() {
            *value == presets[i]
        } else {
            !is_preset
        };
        if active {
            painter.rect_filled(seg.shrink(2.0), 6.0, pal.accent);
        } else if seg_resp.hovered() {
            painter.rect_filled(seg.shrink(2.0), 6.0, pal.active_bg);
        }
        let label = if i < presets.len() {
            format!("{}{}", presets[i], unit)
        } else {
            format!("{} {}{}", custom_label, value, unit)
        };
        let color = if active {
            if pal.dark { Color32::from_rgb(6, 24, 22) } else { Color32::WHITE }
        } else {
            pal.text
        };
        painter.text(
            seg.center(),
            egui::Align2::CENTER_CENTER,
            label,
            egui::FontId::proportional(if seg_w < 72.0 { 11.5 } else { 13.0 }),
            color,
        );
        if seg_resp.clicked() && i < presets.len() && *value != presets[i] {
            *value = presets[i];
            changed = true;
        }
    }
    // Hover + wheel adjusts the custom value (cell style,
    // same segmented look as every other settings cell).
    let steps = wheel_steps(ui, rect, salt) as i64;
    if steps != 0 {
        let next = (*value + steps * step).clamp(min, max);
        if next != *value {
            *value = next;
            changed = true;
        }
    }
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
        .inner_margin(egui::Margin::same(14))
        .show(ui, |ui| {
            // inner margin is 14 each side; pin content to fill
            // and cap it, so long labels/controls can never push
            // the card past the window edge at any DPI (2.9.6).
            let inner_w = (outer_w - 28.0).max(0.0);
            ui.set_width(inner_w);
            ui.set_max_width(inner_w);
            ui.label(RichText::new(title).size(15.0).strong());
            ui.add_space(10.0);
            body(ui);
        });
    ui.add_space(14.0);
}

/// Hold-to-confirm button (2.9.17), fixed top-right of the
/// settings page. Edits are staged in a draft; only holding
/// this button for HOLD_CONFIRM_SECS applies them. A plain
/// click does nothing. Returns true on the frame the hold
/// completes (fires once per press).
fn hold_confirm_button(
    ui: &mut Ui,
    pal: &theme::Palette,
    dirty: bool,
    lang: Lang,
) -> bool {
    let (label, hint) = match (lang, dirty) {
        (Lang::Zh, true) => ("長按確認", "未確認嘅改動唔生效"),
        (Lang::Zh, false) => ("已套用", "冇未確認改動"),
        (Lang::En, true) => ("Hold to confirm", "Unconfirmed changes do not apply"),
        (Lang::En, false) => ("Applied", "No unconfirmed changes"),
    };
    let size = Vec2::new(190.0, 38.0);
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click_and_drag());
    let painter = ui.painter_at(rect);
    let now = ui.ctx().input(|i| i.time);
    let id = egui::Id::new("settings-hold-confirm");
    let mut state: (Option<f64>, bool) = ui.data(|d| d.get_temp(id).unwrap_or((None, false)));
    let mut fired = false;
    if dirty && resp.is_pointer_button_down_on() {
        let start = *state.0.get_or_insert(now);
        if hyperliquid_terminal::settings::hold_progress(start, now) >= 1.0 && !state.1 {
            fired = true;
            state.1 = true;
        }
        ui.ctx().request_repaint();
    } else {
        state = (None, false);
    }
    ui.data_mut(|d| d.insert_temp(id, state));
    let progress = state
        .0
        .map(|start| hyperliquid_terminal::settings::hold_progress(start, now))
        .unwrap_or(0.0);
    // Track + progress fill, radius 8 like every other frame.
    painter.rect_filled(rect, 8.0, pal.hover_bg);
    if progress > 0.0 {
        let fill = Rect::from_min_size(
            rect.min,
            Vec2::new(rect.width() * progress, rect.height()),
        );
        painter.rect_filled(fill, 8.0, pal.accent);
    }
    painter.rect_stroke(
        rect,
        8.0,
        egui::Stroke::new(1.0_f32, if dirty { pal.accent } else { pal.border }),
        egui::StrokeKind::Inside,
    );
    let color = if dirty { pal.text } else { pal.muted };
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
/// draft `s`; nothing applies until `confirmed` (Hold to
/// confirm, 2.9.17). `applied` is only read for dirty state
/// and page language.
pub fn draw(
    ui: &mut Ui,
    applied: &Settings,
    s: &mut Settings,
    texts: &T,
    db_path: &str,
    db_rows: i64,
    db_size: u64,
) -> (bool, bool, SettingsAction) {
    let mut changed = false;
    let mut action = SettingsAction::None;
    let pal = theme::palette(theme::resolve_dark(applied.theme), applied.accent);
    // Cell rects from last frame decide whether the page may
    // scroll (2.9.17): pointer over a settings cell = wheel
    // adjusts that cell only, whole menu does not scroll.
    let prev_cells: Vec<Rect> = ui
        .ctx()
        .data_mut(|d| d.remove_temp(egui::Id::new("settings-cell-rects")))
        .unwrap_or_default();
    let pointer = ui.ctx().input(|i| i.pointer.hover_pos());
    let over_cell = pointer
        .map(|pos| prev_cells.iter().any(|r| r.contains(pos)))
        .unwrap_or(false);
    // Fixed header (not scrolled): title left, Hold to confirm
    // top-right, always reachable.
    let dirty = applied.page_draft_dirty(s);
    let mut confirmed = false;
    ui.horizontal(|ui| {
        ui.vertical(|ui| {
            ui.heading(texts.settings);
            ui.label(
                RichText::new(format!(
                    "Hyperliquid Terminal v{}",
                    env!("CARGO_PKG_VERSION")
                ))
                .small()
                .weak(),
            );
        });
        let spacer = (ui.available_width() - 190.0 - 28.0).max(0.0);
        ui.add_space(spacer);
        confirmed = hold_confirm_button(ui, &pal, dirty, applied.lang);
    });
    ui.add_space(10.0);
    egui::ScrollArea::vertical()
        .auto_shrink([false, false])
        .enable_scrolling(!over_cell)
        .show(ui, |ui| {
        // Full content width minus scrollbar + safety margin
        // (2.9.6): raw available width put cards/toggles under
        // the scrollbar and past the right edge on Win11 DPI
        // scaling; reserve generously, controls size from this.
        let w = (ui.available_width() - 28.0).max(0.0);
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
                if accent_dots(ui, &pal, &mut s.accent, applied.lang, w) {
                    changed = true;
                }
            });
            row(ui, texts.font_size, texts.desc_font, |ui, w| {
                if segmented(
                    ui,
                    &pal,
                    "font",
                    &mut s.font_size,
                    &[
                        (FontSize::Auto, texts.font_auto),
                        (FontSize::Small, texts.font_small),
                        (FontSize::Medium, texts.font_medium),
                        (FontSize::Large, texts.font_large),
                    ],
                    w,
                ) {
                    changed = true;
                }
            });
            row(ui, texts.ticker, texts.desc_ticker, |ui, w| {
                if switch(ui, &pal, "ticker_enabled", &mut s.ticker_enabled, w) {
                    changed = true;
                }
            });
            row(ui, texts.shortcut_hints, texts.desc_shortcut_hints, |ui, w| {
                if switch(ui, &pal, "show_shortcut_hints", &mut s.show_shortcut_hints, w) {
                    changed = true;
                }
            });
            row(ui, texts.ticker_speed, texts.desc_ticker_speed, |ui, w| {
                let mut speed = s.ticker_speed as i64;
                let custom = if applied.lang == Lang::Zh { "自定" } else { "Custom" };
                if preset_wheel(ui, &pal, "ticker_speed", &mut speed,
                        &[30, 60, 90, 120, 180], 10, 240, 10, " px/s", custom, w) {
                    s.ticker_speed = speed as u64;
                    changed = true;
                }
            });
        });

        // ---- Chart ----
        group(ui, &pal, texts.group_chart, |ui| {
            row(ui, texts.default_scope, texts.desc_scope, |ui, w| {
                let opts: Vec<(Scope, &str)> =
                    Scope::ALL.iter().map(|sc| (*sc, sc.label())).collect();
                if segmented(ui, &pal, "scope", &mut s.default_scope, &opts, w) {
                    changed = true;
                }
            });
            row(ui, texts.default_tf, texts.desc_tf, |ui, w| {
                // TF segmented needs owned labels; TIMEFRAMES are &'static
                let opts: Vec<(usize, &str)> =
                    TIMEFRAMES.iter().enumerate().map(|(i, tf)| (i, *tf)).collect();
                let mut idx = TIMEFRAMES.iter().position(|tf| *tf == s.default_tf).unwrap_or(3);
                if segmented(ui, &pal, "tf", &mut idx, &opts, w) {
                    s.default_tf = TIMEFRAMES[idx].to_string();
                    changed = true;
                }
            });
            // 2.9.13: wall columns preset removed — always auto by window width.
            row(ui, texts.points, texts.desc_points, |ui, w| {
                let opts: Vec<(usize, &str)> =
                    POINT_CHOICES.iter().map(|p| (*p, ["60", "90", "180"][match p {
                        60 => 0,
                        90 => 1,
                        _ => 2,
                    }])).collect();
                if segmented(ui, &pal, "points", &mut s.points, &opts, w) {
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
        });

        // ---- Data ----
        group(ui, &pal, texts.group_data, |ui| {
            row(ui, texts.refresh_secs, texts.desc_refresh, |ui, w| {
                let mut secs = s.refresh_secs as i64;
                let custom = if applied.lang == Lang::Zh { "自定" } else { "Custom" };
                if preset_wheel(ui, &pal, "refresh_secs", &mut secs,
                        &[5, 10, 20, 30, 60], 5, 300, 5, texts.seconds_unit, custom, w) {
                    s.refresh_secs = secs as u64;
                    changed = true;
                }
            });
            row(ui, texts.retention_days, texts.desc_retention, |ui, w| {
                let (l30, l90, l180, linf) = if applied.lang == Lang::Zh {
                    ("30 日", "90 日", "180 日", "無限")
                } else {
                    ("30d", "90d", "180d", "Unlimited")
                };
                let opts: Vec<(i64, &str)> =
                    vec![(30, l30), (90, l90), (180, l180), (0, linf)];
                // snap a legacy/custom value to the nearest choice for display
                if ![30, 90, 180, 0].contains(&s.retention_days) {
                    s.retention_days = if s.retention_days < 60 {
                        30
                    } else if s.retention_days < 135 {
                        90
                    } else {
                        180
                    };
                }
                if segmented(ui, &pal, "retention", &mut s.retention_days, &opts, w) {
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
            .on_hover_text(db_path);
            // DB usage (2.9.19): rows + on-disk size (incl. WAL).
            let rows_fmt = {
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
            ui.label(format!("{}: {}", texts.db_size, size_fmt));
            ui.add_space(10.0);
            row(ui, texts.clear_data, texts.desc_clear, |ui, w| {
                // two-step confirmation for the destructive action
                let confirm_id = egui::Id::new("hlwall-clear-confirm");
                let confirming = ui.data(|d| d.get_temp::<bool>(confirm_id).unwrap_or(false));
                if confirming {
                    // right-aligned: label, danger, cancel
                    ui.vertical(|ui| {
                        ui.label(
                            RichText::new(texts.confirm_clear)
                                .color(ui.visuals().error_fg_color),
                        );
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 8.0;
                            let half = ((w - 8.0) / 2.0).max(0.0);
                            let danger = egui::Button::new(
                                RichText::new(texts.clear_data).color(Color32::WHITE),
                            )
                            .fill(pal.down);
                            if ui.add_sized([half, SEG_H], danger).clicked() {
                                action = SettingsAction::ClearData;
                                ui.data_mut(|d| d.insert_temp(confirm_id, false));
                            }
                            if ui
                                .add_sized([half, SEG_H], egui::Button::new(texts.cancel))
                                .clicked()
                            {
                                ui.data_mut(|d| d.insert_temp(confirm_id, false));
                            }
                        });
                    });
                } else {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 0.0;
                        let danger = egui::Button::new(
                            RichText::new(texts.clear_data).color(pal.down),
                        );
                        if ui.add_sized([w, SEG_H], danger).clicked() {
                            ui.data_mut(|d| d.insert_temp(confirm_id, true));
                        }
                    });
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
        });
        // Bottom breathing room: last card never touches / hides
        // under the status bar when scrolled to the end.
        ui.add_space(16.0);
    });
    (changed, confirmed, action)
}
