use egui::{Color32, Pos2, Rect, Stroke, Vec2, Visuals};
use hyperliquid_terminal::settings::{AccentColor, ThemeMode};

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
    // Volume bars reuse up/down (red/green following each candle).
}

fn blend(a: Color32, b: Color32, t: f32) -> Color32 {
    let mix = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
    Color32::from_rgb(mix(a.r(), b.r()), mix(a.g(), b.g()), mix(a.b(), b.b()))
}

pub fn palette(dark: bool, accent: AccentColor) -> Palette {
    let (dark_rgb, light_rgb) = accent.rgb();
    let accent_col = if dark {
        Color32::from_rgb(dark_rgb.0, dark_rgb.1, dark_rgb.2)
    } else {
        Color32::from_rgb(light_rgb.0, light_rgb.1, light_rgb.2)
    };
    if dark {
        Palette {
            dark: true,
            bg: Color32::from_rgb(13, 17, 23),
            cell_bg: Color32::from_rgb(22, 27, 34),
            border: Color32::from_rgb(48, 54, 61),
            text: Color32::from_rgb(230, 237, 243),
            muted: Color32::from_rgb(139, 148, 158),
            up: Color32::from_rgb(46, 189, 133), // vivid green (candles/line/%)
            down: Color32::from_rgb(246, 70, 93), // vivid red
            accent: accent_col,
            sidebar_bg: Color32::from_rgb(16, 21, 28),
            hover_bg: Color32::from_rgb(33, 41, 52),
            active_bg: blend(accent_col, Color32::from_rgb(13, 17, 23), 0.78),
        }
    } else {
        Palette {
            dark: false,
            bg: Color32::from_rgb(246, 248, 250),
            cell_bg: Color32::from_rgb(255, 255, 255),
            border: Color32::from_rgb(208, 215, 222),
            text: Color32::from_rgb(31, 35, 40),
            muted: Color32::from_rgb(101, 109, 118),
            up: Color32::from_rgb(0, 150, 94), // vivid green on light
            down: Color32::from_rgb(211, 47, 47), // vivid red on light
            accent: accent_col,
            sidebar_bg: Color32::from_rgb(234, 238, 242),
            hover_bg: Color32::from_rgb(221, 228, 235),
            active_bg: blend(accent_col, Color32::from_rgb(255, 255, 255), 0.82),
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

pub fn apply(ctx: &egui::Context, dark: bool, accent: AccentColor) {
    let p = palette(dark, accent);
    let mut v = if dark { Visuals::dark() } else { Visuals::light() };
    v.panel_fill = p.bg;
    v.window_fill = p.cell_bg;
    // No stray black surfaces in light theme (panel separators, scroll
    // areas, extreme backgrounds all follow the palette).
    v.extreme_bg_color = p.cell_bg;
    v.faint_bg_color = p.sidebar_bg;
    v.code_bg_color = p.cell_bg;
    v.widgets.noninteractive.bg_fill = p.sidebar_bg;
    v.widgets.inactive.bg_fill = p.hover_bg;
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
    v.selection.stroke.color = p.muted;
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
