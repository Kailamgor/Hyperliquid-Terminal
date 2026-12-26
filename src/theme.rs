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
/// 2.10.23 fork (Yip): LIGHT = Morandi low-saturation
/// tile surfaces (warm grey-green/clay tints derived from
/// the chosen hue, desaturated) with the chosen colour as
/// the site-wide main colour and WHITE as the auxiliary
/// surface (raised/menus); DARK = current ladder pushed
/// toward Hong Kong neon (deep blue-black ground, neon
/// up/down, accent-tinted hairlines/borders so the chosen
/// colour glows through the chrome). Semantic red/green
/// stay readable in both; text contrast checked on the
/// preview screenshots.
pub fn palette(dark: bool, accent_hue: i64) -> Palette {
    let rgb = accent_rgb_for_hue(accent_hue, dark);
    let accent_col = Color32::from_rgb(rgb.0, rgb.1, rgb.2);
    if dark {
        // Hong Kong neon on deep blue-black: surfaces stay
        // a ladder (bg < sidebar < cell < raised), borders
        // and hairlines carry a whisper of the chosen hue.
        let ground = Color32::from_rgb(10, 13, 20);
        Palette {
            dark: true,
            bg: ground,
            cell_bg: Color32::from_rgb(18, 24, 36),
            border: blend(accent_col, Color32::from_rgb(52, 64, 82), 0.78),
            text: Color32::from_rgb(240, 245, 252),
            muted: Color32::from_rgb(172, 184, 198),
            up: Color32::from_rgb(0, 230, 160), // neon green
            down: Color32::from_rgb(255, 70, 110), // neon pink-red
            accent: accent_col,
            sidebar_bg: Color32::from_rgb(13, 17, 26),
            hover_bg: Color32::from_rgb(30, 40, 58),
            active_bg: blend(accent_col, Color32::from_rgb(18, 24, 36), 0.80),
            raised_bg: Color32::from_rgb(27, 36, 52),
            inset_bg: Color32::from_rgb(12, 16, 24),
            hairline: blend(accent_col, Color32::from_rgb(40, 50, 66), 0.85),
            faint: Color32::from_rgb(132, 146, 162),
        }
    } else {
        // Morandi tiles: every surface is the chosen hue
        // washed into warm grey (low saturation), white is
        // the auxiliary (raised) surface, chosen colour is
        // the main signal colour everywhere.
        let tile = |base: Color32, keep: f32| blend(accent_col, base, keep);
        Palette {
            dark: false,
            bg: tile(Color32::from_rgb(228, 229, 222), 0.96),
            cell_bg: tile(Color32::from_rgb(242, 242, 236), 0.95),
            border: tile(Color32::from_rgb(172, 176, 168), 0.82),
            text: Color32::from_rgb(38, 42, 40),
            muted: Color32::from_rgb(96, 102, 98),
            up: Color32::from_rgb(38, 128, 92), // deep Morandi green, readable
            down: Color32::from_rgb(178, 64, 60), // clay red
            accent: accent_col,
            sidebar_bg: tile(Color32::from_rgb(216, 218, 210), 0.94),
            hover_bg: tile(Color32::from_rgb(232, 233, 226), 0.90),
            active_bg: tile(Color32::from_rgb(240, 240, 234), 0.76),
            raised_bg: Color32::WHITE, // white auxiliary
            inset_bg: tile(Color32::from_rgb(230, 231, 224), 0.95),
            hairline: tile(Color32::from_rgb(196, 199, 190), 0.88),
            faint: Color32::from_rgb(128, 134, 128),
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

/// Keycap chip (2.10.12): THE single drawing point for every
/// key reminder app-wide -- popup, bottom hints, cheatsheet,
/// picker, Dock. Same inset fill, hairline, radius 8, 11pt.
pub fn keycap_width(painter: &egui::Painter, key: &str) -> f32 {
    let g = painter.layout_no_wrap(
        key.to_string(), egui::FontId::proportional(11.0), Color32::WHITE);
    (g.size().x + 14.0).max(20.0)
}
pub fn draw_keycap(painter: &egui::Painter, rect: Rect, pal: &Palette, key: &str) {
    painter.rect(rect, 8.0, pal.inset_bg,
        Stroke::new(1.0_f32, pal.hairline), egui::StrokeKind::Inside);
    painter.text(rect.center(), egui::Align2::CENTER_CENTER, key,
        egui::FontId::proportional(11.0), pal.muted);
}
/// Allocate + draw a keycap in a Ui row; returns its rect.
pub fn keycap(ui: &mut egui::Ui, pal: &Palette, key: &str) -> Rect {
    let w = keycap_width(ui.painter(), key);
    let (rect, _) = ui.allocate_exact_size(Vec2::new(w, 18.0), egui::Sense::hover());
    draw_keycap(ui.painter(), rect, pal, key);
    rect
}

/// Wall grid icon (2.10.13): self-drawn vector version of
/// the sidebar Wall (多圖牆) nav icon (the grid glyph),
/// no font dependency. THE back-button icon app-wide --
/// user: return key uses the Wall button icon, not an arrow.
pub fn draw_wall_icon(painter: &egui::Painter, center: Pos2, color: Color32) {
    let half = 7.0;
    let rect = Rect::from_center_size(center, Vec2::splat(half * 2.0));
    let stroke = Stroke::new(1.6_f32, color);
    painter.rect_stroke(rect, 2.0, stroke, egui::StrokeKind::Inside);
    // Orthogonal crosshatch: thirds, like the grid glyph.
    for i in 1..3 {
        let t = -half + (half * 2.0) * i as f32 / 3.0;
        painter.line_segment(
            [Pos2::new(center.x + t, rect.top() + 1.0),
             Pos2::new(center.x + t, rect.bottom() - 1.0)],
            Stroke::new(1.2_f32, color),
        );
        painter.line_segment(
            [Pos2::new(rect.left() + 1.0, center.y + t),
             Pos2::new(rect.right() - 1.0, center.y + t)],
            Stroke::new(1.2_f32, color),
        );
    }
}


/// Sidebar nav icons (2.10.14): self-drawn vectors in the
/// same language as the Wall grid icon -- user: sidebar
/// icons were never replaced (old font glyphs / emoji).
/// No glyph/emoji dependency anywhere in the sidebar.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum NavIcon { Wall, List, Single, Data, Settings, Mini }

pub fn draw_nav_icon(painter: &egui::Painter, icon: NavIcon, center: Pos2, color: Color32) {
    let stroke = Stroke::new(1.6_f32, color);
    match icon {
        NavIcon::Wall => draw_wall_icon(painter, center, color),
        NavIcon::List => {
            // Three rows: dot + line, like list rows.
            for i in -1..=1 {
                let y = center.y + i as f32 * 5.5;
                painter.circle_filled(Pos2::new(center.x - 6.5, y), 1.6, color);
                painter.line_segment(
                    [Pos2::new(center.x - 2.5, y), Pos2::new(center.x + 7.0, y)],
                    stroke,
                );
            }
        }
        NavIcon::Single => {
            // Three candles: wick + body, middle taller.
            for (dx, top, bot) in [(-5.5, -3.0, 4.0), (0.0, -7.0, 2.0), (5.5, -5.0, 5.0)] {
                let x = center.x + dx;
                painter.line_segment(
                    [Pos2::new(x, center.y + top - 2.0), Pos2::new(x, center.y + bot + 2.0)],
                    Stroke::new(1.2_f32, color),
                );
                let body = Rect::from_min_max(
                    Pos2::new(x - 2.0, center.y + top),
                    Pos2::new(x + 2.0, center.y + bot),
                );
                painter.rect_filled(body, 1.0, color);
            }
        }
        NavIcon::Data => {
            // Footprint columns: three stacked cell columns
            // with a centre spine, like the Data page grid.
            for (dx, cells) in [(-5.5f32, 3usize), (0.0, 4), (5.5, 2)] {
                let x = center.x + dx;
                painter.line_segment(
                    [Pos2::new(x, center.y - 7.5), Pos2::new(x, center.y + 7.5)],
                    Stroke::new(1.0_f32, color),
                );
                for i in 0..cells {
                    let y = center.y - 6.0 + i as f32 * 4.2;
                    let cell = Rect::from_min_max(
                        Pos2::new(x - 2.1, y),
                        Pos2::new(x + 2.1, y + 3.2),
                    );
                    painter.rect_filled(cell, 0.8, color);
                }
            }
        }
        NavIcon::Settings => {
            // Gear: ring + hub + eight teeth ticks.
            painter.circle_stroke(center, 5.2, stroke);
            painter.circle_filled(center, 1.8, color);
            for i in 0..8 {
                let a = i as f32 * std::f32::consts::FRAC_PI_4;
                let (sin, cos) = a.sin_cos();
                painter.line_segment(
                    [Pos2::new(center.x + cos * 6.2, center.y + sin * 6.2),
                     Pos2::new(center.x + cos * 8.2, center.y + sin * 8.2)],
                    stroke,
                );
            }
        }
        NavIcon::Mini => {
            let rect = Rect::from_center_size(center, Vec2::splat(14.0));
            painter.rect_stroke(rect, 3.0, stroke, egui::StrokeKind::Inside);
            let block = Rect::from_min_max(
                Pos2::new(rect.left() + 2.0, rect.top() + 2.0),
                rect.center(),
            );
            painter.rect_filled(block, 1.5, color);
        }
    }
}

/// Rank-move mark (2.10.36, Yip pin: "better icons"):
/// a podium triangle over a baseline bar. The triangle
/// says direction; the bar is the rank line the coin
/// rose above (up: triangle over the bar) or dropped
/// below (down: bar over the triangle), so the mark
/// reads as a rank move instead of a generic delta.
/// Self-drawn vector in the sidebar icon language
/// (rounded joins via a same-colour stroke around the
/// filled triangle, bar ends fully rounded), never the
/// \u{25b2}/\u{25bc} glyph and never an emoji -- the
/// Wall corner bubbles must render identically on every
/// platform and match the nav icons. `center` is the
/// icon slot centre; the mark is about 8.6 wide, 9.6
/// tall, the same solid-glyph family as the flame.
pub fn draw_rank_triangle(painter: &egui::Painter, center: Pos2, up: bool, color: Color32) {
    let dir = if up { 1.0 } else { -1.0 };
    let pts = vec![
        Pos2::new(center.x, center.y - dir * 4.2),
        Pos2::new(center.x + 3.8, center.y + dir * 1.5),
        Pos2::new(center.x - 3.8, center.y + dir * 1.5),
    ];
    painter.add(egui::Shape::convex_polygon(
        pts,
        color,
        Stroke::new(1.4_f32, color),
    ));
    // Podium baseline: same width as the triangle base,
    // 1.1 clear of it, ends rounded at half height.
    let (bar_top, bar_bot) = if up { (3.3, 4.7) } else { (-4.7, -3.3) };
    let bar = Rect::from_min_max(
        Pos2::new(center.x - 4.3, center.y + bar_top),
        Pos2::new(center.x + 4.3, center.y + bar_bot),
    );
    painter.rect_filled(bar, 0.7, color);
}

/// 1m-anomaly flame (2.10.36, Yip pin: "better icons"
/// for both bubble icons): a proper flame silhouette
/// instead of the 2.10.35 teardrop -- main tongue with
/// an S-curve tip curling right, a second smaller lick
/// on the left with a notch between the two tips, and
/// three flat layers (deep red-orange outer, orange
/// mid, gold core) plus one detached spark dot, the
/// same endpoint-dot/spark language as the logo ring
/// and the hold/drag sparks. Self-drawn vector in the
/// sidebar icon language, never the fire emoji (system
/// emoji rendering breaks the style and differs per
/// platform); shades are picked per theme so the icon
/// reads on the raised bubble surface in dark and
/// light. `center` is the icon slot centre; the flame
/// is about 9 wide, 12.3 tall, spark inside the slot.
pub fn draw_flame(painter: &egui::Painter, center: Pos2, dark: bool) {
    let (outer, mid, core, spark) = if dark {
        (
            Color32::from_rgb(232, 84, 16),
            Color32::from_rgb(248, 140, 24),
            Color32::from_rgb(255, 208, 84),
            Color32::from_rgb(255, 176, 64),
        )
    } else {
        (
            Color32::from_rgb(208, 72, 10),
            Color32::from_rgb(236, 118, 16),
            Color32::from_rgb(252, 192, 48),
            Color32::from_rgb(232, 128, 20),
        )
    };
    // Sample a cubic bezier chain (relative coords) into
    // a filled path. egui fills paths as a fan from the
    // first point, so every outline stays star-shaped
    // from its tip; the side lick's fan spill lands
    // inside the main body, same colour, so the union
    // is exact.
    fn sample(center: Pos2, seg: &[((f32, f32), (f32, f32), (f32, f32), (f32, f32))],
              scale: f32, dx: f32, dy: f32) -> Vec<Pos2> {
        let mut pts = Vec::new();
        for (p0, p1, p2, p3) in seg {
            for i in 0..12 {
                let t = i as f32 / 12.0;
                let u = 1.0 - t;
                let x = u * u * u * p0.0
                    + 3.0 * u * u * t * p1.0
                    + 3.0 * u * t * t * p2.0
                    + t * t * t * p3.0;
                let y = u * u * u * p0.1
                    + 3.0 * u * u * t * p1.1
                    + 3.0 * u * t * t * p2.1
                    + t * t * t * p3.1;
                pts.push(Pos2::new(
                    center.x + dx + x * scale,
                    center.y + dy + y * scale,
                ));
            }
        }
        pts
    }
    // Main tongue: tip curls right, right belly, round
    // base, left shoulder sweeping back to the tip.
    let body = [
        ((1.1, -6.2), (2.0, -3.8), (4.5, -1.6), (4.4, 1.6)),
        ((4.4, 1.6), (4.3, 4.5), (2.5, 6.1), (0.0, 6.1)),
        ((0.0, 6.1), (-2.7, 6.1), (-4.4, 4.3), (-4.2, 1.0)),
        ((-4.2, 1.0), (-4.0, -1.8), (-1.2, -3.6), (1.1, -6.2)),
    ];
    // Side lick: smaller tip left of the main tip, the
    // notch between them is what makes it read as fire
    // rather than a droplet.
    let lick = [
        ((-3.1, -4.3), (-3.9, -2.0), (-4.7, -0.2), (-4.4, 2.0)),
        ((-4.4, 2.0), (-4.1, 4.3), (-2.7, 5.7), (-1.0, 5.9)),
        ((-1.0, 5.9), (-2.3, 3.4), (-2.7, 0.2), (-3.1, -4.3)),
    ];
    for (pts, fill) in [
        (sample(center, &lick, 1.0, 0.0, 0.0), outer),
        (sample(center, &body, 1.0, 0.0, 0.0), outer),
        (sample(center, &body, 0.64, 0.2, 2.1), mid),
        (sample(center, &body, 0.37, 0.3, 3.8), core),
    ] {
        painter.add(egui::Shape::convex_polygon(pts, fill, Stroke::NONE));
    }
    // Detached spark, up-right of the tip.
    painter.circle_filled(Pos2::new(center.x + 4.35, center.y - 5.15), 0.7, spark);
}

/// THE back button (2.10.13): every back/return control in
/// every window uses this one surface -- the Single "back to
/// Wall" square button language: cell fill, raised on hover,
/// 1px border turning accent on hover/selected, radius 8,
/// Wall grid icon (accent on hover/selected).
/// No page draws its own back button any more.
pub fn back_button_surface(
    painter: &egui::Painter,
    rect: Rect,
    pal: &Palette,
    hovered: bool,
    selected: bool,
) {
    let fill = if selected {
        pal.active_bg
    } else if hovered {
        pal.raised_bg
    } else {
        pal.cell_bg
    };
    painter.rect_filled(rect, 8.0, fill);
    painter.rect_stroke(
        rect,
        8.0,
        Stroke::new(
            if selected { 1.5_f32 } else { 1.0_f32 },
            if hovered || selected { pal.accent } else { pal.border },
        ),
        egui::StrokeKind::Inside,
    );
}

/// Square icon-only back button (Single back-to-Wall).
/// Returns the response; caller handles the click.
pub fn back_button(ui: &mut egui::Ui, pal: &Palette, size: f32) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(size), egui::Sense::click());
    let hovered = resp.hovered();
    back_button_surface(ui.painter(), rect, pal, hovered, false);
    draw_wall_icon(
        ui.painter(),
        rect.center(),
        if hovered { pal.accent } else { pal.text },
    );
    resp
}

/// Wide back button with label (+ optional hint line under
/// it): Settings Back and the leave/restore popup return
/// choice. Same surface + Wall grid icon as the square back
/// button, icon+label centred as one group. `selected`
/// is the popup keyboard selection state.
pub fn back_action_button(
    ui: &mut egui::Ui,
    pal: &Palette,
    label: &str,
    hint: &str,
    width: f32,
    height: f32,
    selected: bool,
) -> bool {
    let (rect, resp) =
        ui.allocate_exact_size(Vec2::new(width.max(0.0), height), egui::Sense::click());
    let hovered = resp.hovered();
    let painter = ui.painter_at(rect);
    back_button_surface(&painter, rect, pal, hovered, selected);
    let fg = if hovered || selected { pal.accent } else { pal.text };
    let label_w = painter
        .layout_no_wrap(
            label.to_string(),
            egui::FontId::proportional(14.0),
            Color32::WHITE,
        )
        .size()
        .x;
    // icon slot 18 + 6 gap + label, centred as a group
    let group_w = 18.0 + 6.0 + label_w;
    let gx = rect.center().x - group_w / 2.0;
    let label_y = if hint.is_empty() {
        rect.center().y
    } else {
        rect.center().y - 7.0
    };
    draw_wall_icon(&painter, Pos2::new(gx + 9.0, label_y), fg);
    painter.text(
        Pos2::new(gx + 24.0, label_y),
        egui::Align2::LEFT_CENTER,
        label,
        egui::FontId::proportional(14.0),
        fg,
    );
    if !hint.is_empty() {
        painter.text(
            Pos2::new(rect.center().x, rect.center().y + 9.0),
            egui::Align2::CENTER_CENTER,
            hint,
            egui::FontId::proportional(10.5),
            pal.muted,
        );
    }
    resp.clicked()
}
