//! Sidebar building blocks: theme icon, nav item, quiet button, mode toggle.
//! Split from main.rs in 2.10.0; behaviour unchanged.

use crate::*;

pub(crate) fn draw_mode_toggle(
    painter: &egui::Painter,
    rect: Rect,
    label: &str,
    on: bool,
    hold_frac: f32,
    hold_release: Option<(f32, f32)>,
    _ppp: f32,
    pal: &theme::Palette,
) {
    anim::hold_surface(painter, rect, hold_frac, hold_release, on, pal);
    // Narrow cell (Dock mode cell = ticker cell, 2.10.2):
    // glyph and label shrink to fit, never overflow.
    let narrow = rect.width() < 150.0;
    let glyph_x = if narrow { 13.0 } else { 17.0 };
    let label_x = if narrow { 24.0 } else { 30.0 };
    let mut font_pt = 13.0;
    let avail = (rect.width() - label_x - 6.0).max(20.0);
    loop {
        let w = painter
            .layout_no_wrap(label.to_string(), egui::FontId::proportional(font_pt), pal.text)
            .size()
            .x;
        if w <= avail || font_pt <= 9.0 {
            break;
        }
        font_pt *= (avail / w).clamp(0.85, 0.98);
    }
    // Mode glyph: window outline with a filled corner block.
    let glyph = Rect::from_center_size(
        egui::Pos2::new(rect.left() + glyph_x, rect.center().y),
        Vec2::splat(13.0),
    );
    painter.rect_stroke(glyph, 3.0, egui::Stroke::new(1.4_f32, pal.accent), egui::StrokeKind::Inside);
    let block = Rect::from_min_max(
        egui::Pos2::new(glyph.left() + 2.0, glyph.top() + 2.0),
        egui::Pos2::new(glyph.center().x, glyph.center().y),
    );
    painter.rect_filled(block, 1.5, pal.accent);
    painter.text(
        egui::Pos2::new(rect.left() + label_x, rect.center().y),
        egui::Align2::LEFT_CENTER,
        label,
        egui::FontId::proportional(font_pt),
        pal.text,
    );
}


pub(crate) fn theme_icon_button(
    ui: &mut egui::Ui,
    mode: ThemeMode,
    label: &str,
    selected: bool,
    pal: &theme::Palette,
    width: f32,
) -> bool {
    let (rect, _) =
        ui.allocate_exact_size(Vec2::new(width, 30.0), egui::Sense::hover());
    // Hit area (2.10.64): visual 52x30, hit grows +-4x
    // (half the 8pt row gap) and +-3y into row spacing.
    let resp = ui.interact(
        anim::hit_rect(rect, Vec2::new(width + 8.0, 44.0), (4.0, 3.0, 4.0, 3.0)),
        ui.id().with(("theme-icon", label)),
        egui::Sense::click(),
    );
    let painter = ui.painter_at(rect);
    let bg = if selected {
        pal.active_bg
    } else if resp.hovered() {
        pal.hover_bg
    } else {
        pal.cell_bg
    };
    painter.rect(rect, 8.0, bg, egui::Stroke::new(1.0, if selected { pal.accent } else { pal.border }), egui::StrokeKind::Inside);
    let fg = if selected { pal.accent } else { pal.muted };
    theme::draw_theme_icon(&painter, mode, rect.center(), 18.0, fg, bg);
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
        .hover_text(label)
        .clicked()
}

/// One sidebar navigation row: icon + label (+ optional sub-label),
/// accent bar + tinted background when active, hover tint otherwise.
/// Layout concept only (card-style sidebar nav), written from scratch.
pub(crate) fn nav_item(
    ui: &mut egui::Ui,
    icon: theme::NavIcon,
    label: &str,
    sub: Option<&str>,
    active: bool,
    pal: &theme::Palette,
    draggable: bool,
) -> (bool, Rect, bool, bool, Option<Pos2>) {
    // All nav rows one height (2.9.42 tidy): the Single
    // coin sub-label sits right-aligned on the same line
    // instead of a second orphan line making its row taller.
    let height = 42.0;
    let width = ui.available_width();
    let sense = if draggable { egui::Sense::click_and_drag() } else { egui::Sense::click() };
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, height), egui::Sense::hover());
    // Hit area (2.10.64): 42 -> 44 tall, +-1y into the
    // ~10pt row gap; returned rect stays the visual one
    // (indicator / focus frame never grow).
    let resp = ui.interact(
        anim::hit_rect(rect, Vec2::new(width, 44.0), (0.0, 1.0, 0.0, 1.0)),
        ui.id().with(("nav-item", label)),
        sense,
    );
    let painter = ui.painter_at(rect);
    if resp.is_pointer_button_down_on() {
        painter.rect_filled(rect, 8.0, pal.active_bg);
    } else if active {
        // 2.9.45: active nav = active tint + hairline frame
        // + accent bar inset inside the radius (never a
        // solid accent slab, bar never pierces the corner).
        painter.rect(rect, 8.0, pal.active_bg,
            egui::Stroke::new(1.0_f32, pal.hairline), egui::StrokeKind::Inside);
        // Accent bar is the sliding shared indicator
        // drawn in frame.rs (2.10.5), not per-row.
    } else if resp.hovered() {
        painter.rect_filled(rect, 8.0, pal.hover_bg);
    }
    let fg = if active { pal.text } else { pal.muted };
    let icon_fg = if active { pal.accent } else { pal.faint };
        // Self-drawn vector icon (2.10.14), centred in the
        // same 14..42 slot the old glyph occupied.
        theme::draw_nav_icon(&painter, icon, Pos2::new(rect.left() + 22.0, rect.center().y), icon_fg);
        painter.text(
            Pos2::new(rect.left() + 42.0, rect.center().y),
            egui::Align2::LEFT_CENTER,
            label,
            egui::FontId::proportional(15.0),
            fg,
        );
        if let Some(sub) = sub {
            // Right-aligned, auto-fit so a long coin name
            // never truncates or collides with the label.
            let avail = (rect.width() - 42.0 - 64.0).max(24.0);
            let mut pt = 11.5_f32;
            loop {
                let w = ui.fonts(|f| {
                    f.layout_no_wrap(sub.to_string(), egui::FontId::proportional(pt), pal.muted)
                        .size().x
                });
                if w <= avail || pt <= 8.5 { break; }
                pt *= (avail / w).clamp(0.82, 0.98);
            }
            painter.text(
                Pos2::new(rect.right() - 12.0, rect.center().y),
                egui::Align2::RIGHT_CENTER,
                sub,
                egui::FontId::proportional(pt),
                pal.muted,
            );
        }
    // 2.9.13: no grip dots, sidebar order fixed, no drag reorder.
    let pointer = resp.interact_pointer_pos();
    let resp = resp.on_hover_cursor(if draggable {
        egui::CursorIcon::Grab
    } else {
        egui::CursorIcon::PointingHand
    });
    (resp.clicked(), rect, resp.dragged(), resp.drag_stopped(), pointer)
}


/// Quiet toolbar button (2.9.1): no filled highlight. Selected =
/// accent-coloured text + thin underline; hover gets a faint bg.
pub(crate) fn quiet_button(ui:&mut egui::Ui,label:&str,selected:bool,size:Vec2,pal:&theme::Palette)->egui::Response{
    let (rect,resp)=ui.allocate_exact_size(size,egui::Sense::click());
    let painter=ui.painter_at(rect);
    if resp.hovered() || resp.is_pointer_button_down_on() {
        painter.rect_filled(rect, 8.0,pal.hover_bg);
    }
    painter.text(rect.center(),egui::Align2::CENTER_CENTER,label,
        egui::FontId::proportional(13.5),
        if selected { pal.accent } else { pal.muted });
    if selected {
        // Clean selected underline (2.9.3): pixel-snapped filled
        // bar, no anti-aliased glow/uneven ends.
        let ppp=ui.ctx().pixels_per_point().max(0.5);
        let snap=|v:f32| (v*ppp).round()/ppp;
        let bar=Rect::from_min_max(
            Pos2::new(snap(rect.left()+10.0),snap(rect.bottom()-4.0)),
            Pos2::new(snap(rect.right()-10.0),snap(rect.bottom()-2.0)));
        painter.rect_filled(bar,1.0,pal.accent);
    }
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}


