use egui::{Color32, Pos2, Rect, Stroke, Vec2, Visuals};
use hyperliquid_terminal::settings::{accent_rgb_for_hue, ThemeMode};

#[derive(Clone, Copy)]
pub struct Palette {
    pub dark: bool,
    pub bg: Color32,
    pub cell_bg: Color32,
    pub border: Color32,
    pub text: Color32,
    pub muted: Color32,
    pub up: Color32,
    pub down: Color32,
    pub accent: Color32,
    pub sidebar_bg: Color32,
    pub hover_bg: Color32,
    pub active_bg: Color32,
    // 2.9.45 design-system tokens: one surface ladder for
    // every surface (title / ticker / sidebar / header /
    // cards / list / settings / dock / menus / status).
    // bg < sidebar < cell < raised; inset is the recessed
    // track behind segmented/slider/dropdown controls.
    pub raised_bg: Color32,
    pub inset_bg: Color32,
    pub hairline: Color32,
    pub faint: Color32,
    // Volume bars reuse up/down (red/green following each candle).
}

fn blend(a: Color32, b: Color32, t: f32) -> Color32 {
    let mix = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
    Color32::from_rgb(mix(a.r(), b.r()), mix(a.g(), b.g()), mix(a.b(), b.b()))
}

/// Palette from the custom accent hue (2.9.29 slider).
pub fn palette(dark: bool, accent_hue: i64) -> Palette {
    let rgb = accent_rgb_for_hue(accent_hue, dark);
    let accent_col = Color32::from_rgb(rgb.0, rgb.1, rgb.2);
    if dark {
        Palette {
            dark: true,
            bg: Color32::from_rgb(10, 14, 19),
            cell_bg: Color32::from_rgb(18, 24, 33),
            border: Color32::from_rgb(42, 52, 66),
            text: Color32::from_rgb(232, 238, 245),
            muted: Color32::from_rgb(148, 160, 173),
            up: Color32::from_rgb(46, 189, 133), // vivid green (candles/line/%)
            down: Color32::from_rgb(246, 70, 93), // vivid red
            accent: accent_col,
            sidebar_bg: Color32::from_rgb(13, 18, 25),
            hover_bg: Color32::from_rgb(30, 39, 51),
            active_bg: blend(accent_col, Color32::from_rgb(18, 24, 33), 0.82),
            raised_bg: Color32::from_rgb(26, 34, 45),
            inset_bg: Color32::from_rgb(12, 17, 24),
            hairline: Color32::from_rgb(32, 41, 53),
            faint: Color32::from_rgb(102, 115, 129),
        }
    } else {
        Palette {
            dark: false,
            bg: Color32::from_rgb(221, 226, 232), // light grey, no white (2.9.39)
            cell_bg: Color32::from_rgb(234, 237, 241),
            border: Color32::from_rgb(178, 188, 199),
            text: Color32::from_rgb(27, 33, 41),
            muted: Color32::from_rgb(88, 100, 112),
            up: Color32::from_rgb(0, 150, 94), // vivid green on light
            down: Color32::from_rgb(211, 47, 47), // vivid red on light
            accent: accent_col,
            sidebar_bg: Color32::from_rgb(210, 216, 224),
            hover_bg: Color32::from_rgb(204, 212, 220),
            active_bg: blend(accent_col, Color32::from_rgb(234, 237, 241), 0.84),
            raised_bg: Color32::from_rgb(239, 242, 245),
            inset_bg: Color32::from_rgb(226, 230, 236),
            hairline: Color32::from_rgb(198, 206, 215),
            faint: Color32::from_rgb(120, 131, 142),
        }
    }
}

/// Resolve Light/Dark/System. System reads the Windows registry
/// (AppsUseLightTheme); on other platforms falls back to dark.
pub fn resolve_dark(mode: ThemeMode) -> bool {
    match mode {
        ThemeMode::Dark => true,
        ThemeMode::Light => false,
        ThemeMode::System => system_is_dark(),
    }
}

#[cfg(windows)]
fn system_is_dark() -> bool {
    use winreg::enums::HKEY_CURRENT_USER;
    use winreg::RegKey;
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    if let Ok(key) = hkcu.open_subkey(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize") {
        if let Ok(v) = key.get_value::<u32, _>("AppsUseLightTheme") {
            return v == 0;
        }
    }
    true
}

#[cfg(not(windows))]
fn system_is_dark() -> bool {
    // Best effort on Linux: GTK_THEME hint, else dark.
    if let Ok(v) = std::env::var("GTK_THEME") {
        return v.to_lowercase().contains("dark");
    }
    true
}

pub fn apply(ctx: &egui::Context, dark: bool, accent_hue: i64) {
    let p = palette(dark, accent_hue);
    let mut v = if dark { Visuals::dark() } else { Visuals::light() };
    v.panel_fill = p.bg;
    v.window_fill = p.raised_bg;
    // No stray black surfaces in light theme (panel separators, scroll
    // areas, extreme backgrounds all follow the palette).
    v.extreme_bg_color = p.inset_bg;
    v.faint_bg_color = p.sidebar_bg;
    v.code_bg_color = p.cell_bg;
    v.widgets.noninteractive.bg_fill = p.cell_bg;
    v.widgets.inactive.bg_fill = p.cell_bg;
    v.widgets.inactive.fg_stroke.color = p.text;
    v.widgets.open.bg_fill = p.active_bg;
    v.override_text_color = Some(p.text);
    v.widgets.noninteractive.bg_stroke.color = p.border;
    v.widgets.hovered.bg_fill = p.hover_bg;
    v.widgets.hovered.fg_stroke.color = p.text;
    v.widgets.active.bg_fill = p.active_bg;
    v.widgets.active.fg_stroke.color = p.text;
    // Unified rounded corners (2.9.7): every framed surface —
    // widgets, windows, menus — radius 8 with grey border.
    v.window_corner_radius = egui::CornerRadius::same(8);
    v.menu_corner_radius = egui::CornerRadius::same(8);
    v.window_stroke = egui::Stroke::new(1.0_f32, p.border);
    v.selection.bg_fill = p.active_bg;
    v.selection.stroke.color = p.accent;
    // Button frame alignment (2.9.11): egui's default hovered
    // expansion (2px) made hovered buttons grow past their
    // neighbours and the border sit off the layout rect.
    // Every widget state: expansion 0, 1px grey border, radius
    // 8 — frame outer edge == allocated rect, always.
    for w in [
        &mut v.widgets.noninteractive,
        &mut v.widgets.inactive,
        &mut v.widgets.hovered,
        &mut v.widgets.active,
        &mut v.widgets.open,
    ] {
        w.corner_radius = egui::CornerRadius::same(8);
        w.expansion = 0.0;
        w.bg_stroke = egui::Stroke::new(1.0_f32, p.border);
    }
    // Buttons paint weak_bg_fill, not bg_fill (2.9.45):
    // without this every egui Button stayed default grey
    // (60,60,60) while custom-drawn controls followed the
    // palette -- the main source of the old mixed look.
    v.widgets.noninteractive.weak_bg_fill = p.cell_bg;
    v.widgets.inactive.weak_bg_fill = p.cell_bg;
    v.widgets.hovered.weak_bg_fill = p.raised_bg;
    v.widgets.active.weak_bg_fill = p.active_bg;
    v.widgets.open.weak_bg_fill = p.active_bg;
    ctx.set_visuals(v);
    ctx.style_mut(|style| {
        style.spacing.item_spacing = egui::vec2(8.0, 6.0);
        style.spacing.button_padding = egui::vec2(10.0, 6.0);
    });
}

/// Draw a theme icon with the painter (no font glyph dependency —
/// Microsoft JhengHei / egui default fonts have no reliable
/// sun/moon/monitor glyphs, they would render as tofu boxes):
/// Light = sun (disc + 8 rays), Dark = crescent moon,
/// System = monitor (screen + stand). `cutout` is the background
/// colour behind the icon, used to carve the crescent.
pub fn draw_theme_icon(
    painter: &egui::Painter,
    mode: ThemeMode,
    center: Pos2,
    size: f32,
    color: Color32,
    cutout: Color32,
) {
    let r = size / 2.0;
    let stroke = Stroke::new((size / 9.0).max(1.2), color);
    match mode {
        ThemeMode::Light => {
            painter.circle_filled(center, r * 0.42, color);
            for i in 0..8 {
                let a = i as f32 * std::f32::consts::FRAC_PI_4;
                let dir = Vec2::new(a.cos(), a.sin());
                painter.line_segment(
                    [center + dir * (r * 0.62), center + dir * r],
                    stroke,
                );
            }
        }
        ThemeMode::Dark => {
            // crescent: filled disc minus an offset disc of bg colour
            painter.circle_filled(center, r * 0.92, color);
            painter.circle_filled(
                center + Vec2::new(r * 0.48, -r * 0.34),
                r * 0.78,
                cutout,
            );
        }
        ThemeMode::System => {
            let screen = Rect::from_center_size(
                center + Vec2::new(0.0, -r * 0.18),
                Vec2::new(size * 0.98, size * 0.68),
            );
            painter.rect_stroke(screen, 2.0, stroke, egui::StrokeKind::Inside);
            // stand neck + base
            painter.line_segment(
                [
                    Pos2::new(center.x, screen.bottom()),
                    Pos2::new(center.x, center.y + r * 0.72),
                ],
                stroke,
            );
            painter.line_segment(
                [
                    Pos2::new(center.x - r * 0.55, center.y + r * 0.85),
                    Pos2::new(center.x + r * 0.55, center.y + r * 0.85),
                ],
                stroke,
            );
        }
    }
}

/// The one app logo (2.9.47): the exe icon itself, not a
/// redrawn approximation. Pixels are assets/icon.png
/// (A version, ring radius 22) downscaled once to
/// assets/icon-128.rgba and embedded; every logo in the
/// UI -- Dashboard title bar, Dock title bar, sidebar
/// brand block, all pages/modes top-left -- draws this
/// same texture.
pub fn draw_logo(painter: &egui::Painter, rect: Rect, _pal: &Palette) {
    let w = rect.width().min(rect.height());
    let tile = Rect::from_center_size(rect.center(), Vec2::splat(w));
    let ctx = painter.ctx().clone();
    let tex_id = egui::Id::new("exe_icon_a_texture");
    let cached: Option<egui::TextureHandle> =
        ctx.data(|d| d.get_temp::<egui::TextureHandle>(tex_id));
    let tex = match cached {
        Some(t) => t,
        None => {
            let bytes: &[u8] = include_bytes!("../assets/icon-128.rgba");
            let img = egui::ColorImage::from_rgba_unmultiplied([128, 128], bytes);
            let t = ctx.load_texture("exe_icon_a", img, egui::TextureOptions::LINEAR);
            ctx.data_mut(|d| d.insert_temp(tex_id, t.clone()));
            t
        }
    };
    painter.image(
        tex.id(),
        tile,
        Rect::from_min_max(Pos2::new(0.0, 0.0), Pos2::new(1.0, 1.0)),
        Color32::WHITE,
    );
}

/// Selected-item marker (2.10.4): accent disc with a
/// contrasting check, drawn as vector shapes. The U+2713
/// glyph is missing from the Windows UI font stack and
/// rendered as a tofu box in dropdowns, so never draw the
/// check as text.
pub fn draw_check(painter: &egui::Painter, center: Pos2, accent: Color32, on_accent: Color32) {
    painter.circle_filled(center, 8.0, accent);
    let stroke = Stroke::new(1.8_f32, on_accent);
    let a = Pos2::new(center.x - 3.8, center.y + 0.2);
    let b = Pos2::new(center.x - 1.2, center.y + 3.0);
    let c = Pos2::new(center.x + 4.2, center.y - 3.4);
    painter.line_segment([a, b], stroke);
    painter.line_segment([b, c], stroke);
    painter.circle_filled(b, 0.9, on_accent);
}
