//! Keyboard/focus gestures and picker/cursor rules (split from model.rs in 2.10.42; behaviour unchanged).

use super::*;

/// Timeframe -> Points/Grid -> Main -> back to Sidebar, a closed
/// loop with no dead end. Shift+Tab walks it backwards. The loop
/// is an added layer: until Tab first activates it, every legacy
/// key keeps its exact old meaning.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FocusZone {
    Sidebar,
    Market,
    Timeframe,
    PointsGrid,
    Main,
}

impl FocusZone {
    pub const ALL: [FocusZone; 5] = [
        FocusZone::Sidebar,
        FocusZone::Market,
        FocusZone::Timeframe,
        FocusZone::PointsGrid,
        FocusZone::Main,
    ];
    pub fn next(self) -> FocusZone {
        let i = Self::ALL.iter().position(|z| *z == self).unwrap_or(0);
        Self::ALL[(i + 1) % Self::ALL.len()]
    }
    pub fn prev(self) -> FocusZone {
        let i = Self::ALL.iter().position(|z| *z == self).unwrap_or(0);
        Self::ALL[(i + Self::ALL.len() - 1) % Self::ALL.len()]
    }
    pub fn label_zh(self) -> &'static str {
        match self {
            FocusZone::Sidebar => "側欄",
            FocusZone::Market => "市場",
            FocusZone::Timeframe => "TF",
            FocusZone::PointsGrid => "折點/格數",
            FocusZone::Main => "主內容",
        }
    }
    pub fn label_en(self) -> &'static str {
        match self {
            FocusZone::Sidebar => "Sidebar",
            FocusZone::Market => "Market",
            FocusZone::Timeframe => "TF",
            FocusZone::PointsGrid => "Points/Grid",
            FocusZone::Main => "Main",
        }
    }
}

/// Floating panels are mutually exclusive (2.9): opening one
/// closes the others, so they can never stack and trap the UI
/// (the old bug: alerts floating over shortcuts, both "active").
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Panel {
    None,
    Picker,
}

/// Esc precedence: close the picker first, then drop the focus
/// cursor, then leave the page. Esc always has somewhere to go.
/// (The ? shortcuts panel was removed in 2.9.2; the hold-Tab
/// cheatsheet is the only shortcut overlay.)
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EscAction {
    ClosePicker,
    BlurFocus,
    BackToWall,
    None,
}

pub fn esc_action(
    panel: Panel,
    focus_active: bool,
    on_wall: bool,
) -> EscAction {
    if panel == Panel::Picker {
        EscAction::ClosePicker
    } else if focus_active {
        EscAction::BlurFocus
    } else if !on_wall {
        EscAction::BackToWall
    } else {
        EscAction::None
    }
}


/// Sidebar entries that can be drag-reordered (2.9.1). Settings is
/// deliberately NOT in this list: it is pinned to the bottom of
/// the sidebar (above language/theme) and never moves.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SidebarItem { Wall, Ripple, List, Single, Mini }
impl SidebarItem {
    // 2.10.51 (Yip: tab 2): Grid Ripple sits second --
    // Wall / Grid Ripple / List / Single, Settings pinned
    // bottom. F1..F5 follow this position order.
    pub const DEFAULT_ORDER: [SidebarItem; 5] = [
        SidebarItem::Wall, SidebarItem::Ripple, SidebarItem::List,
        SidebarItem::Single, SidebarItem::Mini,
    ];
    pub fn key(self) -> &'static str {
        match self { SidebarItem::Wall=>"wall", SidebarItem::Ripple=>"ripple", SidebarItem::List=>"list",
            SidebarItem::Single=>"single", SidebarItem::Mini=>"mini" }
    }
    pub fn from_key(v:&str)->Option<SidebarItem>{
        SidebarItem::DEFAULT_ORDER.iter().copied().find(|i|i.key()==v)
    }
}
/// Parse a stored sidebar order, tolerating junk/duplicates/missing
/// items and legacy "settings"/"shortcuts" entries (both dropped:
/// settings is pinned to the bottom, the shortcuts entry was
/// removed in 2.9.2). Missing items append in default order.
pub fn parse_sidebar_order(stored:&str)->Vec<SidebarItem>{
    let mut out:Vec<SidebarItem>=Vec::new();
    for part in stored.split(|c| c==',' || c=='\n') {
        if let Some(item)=SidebarItem::from_key(part.trim()) {
            if !out.contains(&item) { out.push(item); }
        }
    }
    for item in SidebarItem::DEFAULT_ORDER {
        if !out.contains(&item) {
            // Grid Ripple (2.10.51) is tab 2 by the user's
            // word: a stored pre-Ripple order gains it in
            // second place, not appended after Single.
            if item == SidebarItem::Ripple && !out.is_empty() {
                out.insert(1.min(out.len()), item);
            } else {
                out.push(item);
            }
        }
    }
    out
}
pub fn sidebar_order_key(order:&[SidebarItem])->String{
    order.iter().map(|i|i.key()).collect::<Vec<_>>().join(",")
}
/// Move the item at `from` to index `to` (drag reorder), clamped.
pub fn move_sidebar_item(order:&mut Vec<SidebarItem>, from:usize, to:usize){
    if order.is_empty() || from>=order.len() { return; }
    let to=to.min(order.len()-1);
    if from==to { return; }
    let item=order.remove(from);
    order.insert(to,item);
}

/// Tab directly cycles sidebar pages (2.9.6; 2.10.23
/// Settings back in the loop -- Yip: settings now apply
/// immediately, so Tab can enter Settings again):
/// Wall -> List -> Single -> Settings -> Wall, following
/// the user's sidebar drag order for the three mode pages
/// (Mini is a window state, not a page, skipped; Settings
/// is pinned last). Shift+Tab walks backwards. Hold Tab
/// shows the cheatsheet on every page, Settings included.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TabPage { Wall, Ripple, List, Single, Settings }
fn tab_pages(order: &[SidebarItem]) -> Vec<TabPage> {
    // Visual sidebar order: drag-ordered Wall/List/Single,
    // Settings last. Mini is not a page. Data / Smart
    // Money pages removed in 2.10.50 (Yip: 數據 聰明錢 移除);
    // stored "data"/"smart" sidebar entries parse to
    // nothing and never re-enter the cycle.
    let mut pages: Vec<TabPage> = order.iter().filter_map(|i| match i {
        SidebarItem::Wall => Some(TabPage::Wall),
        SidebarItem::Ripple => Some(TabPage::Ripple),
        SidebarItem::List => Some(TabPage::List),
        SidebarItem::Single => Some(TabPage::Single),
        SidebarItem::Mini => None,
    }).collect();
    for p in [TabPage::Wall, TabPage::Ripple, TabPage::List, TabPage::Single] {
        if !pages.contains(&p) { pages.push(p); }
    }
    pages.push(TabPage::Settings);
    pages
}
pub fn tab_cycle_page(order: &[SidebarItem], cur: TabPage, dir: i32) -> TabPage {
    let pages = tab_pages(order);
    let i = pages.iter().position(|p| *p == cur).unwrap_or(0) as i32;
    pages[(i + dir).rem_euclid(pages.len() as i32) as usize]
}

/// Smooth wheel stepping (2.10.23, Yip: wheel behaviour
/// smooth): callers feed egui's smooth_scroll_delta --
/// which spreads one notch over several frames -- into a
/// fractional accumulator; whole steps are emitted as the
/// accumulated travel crosses each threshold, the remainder
/// is kept. A fast flick therefore steps gradually over
/// consecutive frames instead of jumping several steps in
/// one frame, and a slow trackpad drag still adds up to a
/// step. End stops stay with the callers (clamp), exactly
/// as before. Returns (steps, remainder).
pub fn wheel_steps(accum: f32, delta: f32, threshold: f32) -> (i32, f32) {
    let total = accum + delta;
    let steps = (total / threshold).trunc() as i32;
    (steps, total - steps as f32 * threshold)
}

/// Dock hover wheel -> coin steps (2.10.28, Yip: one
/// scroll jumped to the last Top-48 coin). Root causes
/// fixed together: (1) one Windows notch is LineDelta
/// 3 lines x egui line_scroll_speed 40 = 120 points,
/// so the old 40-point threshold turned one notch into
/// 3 coins -- the Dock threshold is now 120, one notch
/// = one coin, trackpad pixels accumulate to the same
/// 120; (2) emitted steps are capped at 3 per frame
/// and any excess travel is dropped (remainder clamped
/// below one step), so a free-spin flick or a huge
/// smooth-delta burst can never run to the pool end in
/// one gesture; (3) ends stop, never wrap (the auto
/// carousel is the only wrapping path). Sign: egui
/// wheel down is negative delta = next coin (+1).
/// Returns (coin_steps, remainder).
pub fn dock_wheel_coin_steps(accum: f32, delta: f32) -> (i32, f32) {
    let (raw, rem) = wheel_steps(accum, delta, 120.0);
    let steps = (-raw).clamp(-3, 3);
    (steps, rem.clamp(-119.0, 119.0))
}

/// Party-popper fade (2.10.28): 1.0 until frac 0.62,

/// but stops at both ends — wheel never wraps. Tab keeps
/// cycling via tab_cycle_page.
pub fn tab_step_page(order: &[SidebarItem], cur: TabPage, dir: i32) -> TabPage {
    let pages = tab_pages(order);
    let i = pages.iter().position(|p| *p == cur).unwrap_or(0) as i32;
    pages[(i + dir).clamp(0, pages.len() as i32 - 1) as usize]
}

/// Sidebar focus isolation (2.9.3): while sidebar focus is
/// active only these keys act; every global shortcut (arrows
/// left/right, 1-4, letters/search, function letters, Space,
/// F1-F5) is swallowed so it cannot hit the page underneath.
pub fn sidebar_focus_allows(key: &str) -> bool {
    matches!(key, "up" | "down" | "enter" | "tab" | "esc")
}

/// Long-press Esc (2.9.3): hold >= 400ms opens Settings; a short
/// tap keeps the old unwind-one-layer meaning and Esc Esc still
/// lands on Wall. Once the long press fires, releasing must not
/// also unwind a layer.
pub const ESC_LONG_PRESS_MS: u64 = 400;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EscGesture { Pending, ShortTap, LongPress }
pub fn classify_esc(held_ms: u64, released: bool) -> EscGesture {
    if held_ms >= ESC_LONG_PRESS_MS { EscGesture::LongPress }
    else if released { EscGesture::ShortTap }
    else { EscGesture::Pending }
}

/// Long-press Tab (2.9.1): hold >= 400ms shows the cheatsheet
/// overlay while held; a short tap cycles the focus loop on
/// release, so short taps stay instant-feeling (no wait to
/// decide: the cycle fires the moment the key comes up).
pub const TAB_LONG_PRESS_MS: u64 = 400;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TabGesture { Pending, ShortTap, LongPress }
pub fn classify_tab(held_ms:u64, released:bool)->TabGesture{
    if held_ms>=TAB_LONG_PRESS_MS { TabGesture::LongPress }
    else if released { TabGesture::ShortTap }
    else { TabGesture::Pending }
}

/// Wall selection-frame visibility (2.10.24, Yip: no mouse
/// or keyboard input, no selection frame): the frame is an
/// input signal, not a permanent decoration. It shows at
/// full strength right after mouse movement over the Wall
/// or a key press, holds, then fades out over the last
/// 0.3s and is gone 2.5s after the last input. No input
/// yet (elapsed None, e.g. fresh start with a still mouse)
/// means no frame at all. Returns alpha factor 0..=1.
pub const WALL_SELECTION_HOLD_SECS: f32 = 2.2;
pub const WALL_SELECTION_FADE_SECS: f32 = 0.3;
pub fn wall_selection_alpha(elapsed_secs: Option<f32>) -> f32 {
    match elapsed_secs {
        None => 0.0,
        Some(e) if e <= WALL_SELECTION_HOLD_SECS => 1.0,
        Some(e) if e >= WALL_SELECTION_HOLD_SECS + WALL_SELECTION_FADE_SECS => 0.0,
        Some(e) => (1.0 - (e - WALL_SELECTION_HOLD_SECS)
            / WALL_SELECTION_FADE_SECS).clamp(0.0, 1.0),
    }
}

/// Checking orb motion (2.10.30, Yip: back to the earlier
/// slow-to-fast -- "version checking from slow to fast",
/// replacing the 2.10.25 random agitation). One trunk: a
/// single agitation value in 0..=1 ramps monotonically
/// calm -> agitated over the check's minimum duration
/// (smoothstep of elapsed/duration, so it starts gentle,
/// gathers pace, and settles at full speed; a check that
/// runs long simply stays at full speed, never frantic).
/// The same value drives the orb rotation speed, the
/// checking-wave amplitude / frequency / travel speed,
/// the orb brightness and the flowing border beam
/// (2.10.30: the beam laps the version button several
/// times, slow -> fast, tail stretching and brightening
/// as it accelerates -- variation without random speed
/// reversals), so the whole pill reads as one state.
/// Speed bands are the approved slow ones: rotation
/// 0.18..=0.72 rad/s (0.4x..1.6x of the 0.45 constant),
/// wave 0.9..=2.3 rad/s, beam 0.30..=1.25 laps/s
/// (integrated over a 3-5s check that is roughly
/// 2.3-3.9 laps). All phases are INTEGRATED from the
/// instantaneous speed (phase += speed(agitation) * dt),

/// (e.g. the picker star) still show. One gate for the
/// whole app -- see util::hover_text.
pub fn tooltip_suppressed(
    picker_open: bool,
    header_menu_open: bool,
    cheatsheet_open: bool,
    settings_dropdown_open: bool,
    context_menu_open: bool,
) -> bool {
    picker_open
        || header_menu_open
        || cheatsheet_open
        || settings_dropdown_open
        || context_menu_open
}

/// Picker hover-release (2.10.30, Yip: moving to the
/// main screen area releases the picker so Market / TF
/// and the other header buttons are operable). The
/// picker opens in the main area below the header, so
/// the header is never covered; on top of that, once
/// the pointer has been INSIDE the picker (armed), moving
/// it out to the header/main area closes the picker.
/// Arming matters: a keyboard-opened picker (1/2/3)
/// with the mouse parked elsewhere must not instantly
/// close, and a click-opened picker must survive the
/// pointer still sitting on the coin button. A context
/// menu opened from a picker row extends outside the
/// picker rect, so it holds the release while open.
pub fn picker_hover_release(
    armed: bool,
    pointer_inside_picker: bool,
    context_menu_open: bool,
) -> bool {
    armed && !pointer_inside_picker && !context_menu_open
}

/// Picker top edge (2.10.30): in the main screen area,
/// below the universal header (coin / Market / TF /
/// points row), never covering it. `header_bottom` is
/// last frame's measured header-panel bottom; before
/// the first header frame (0) fall back below title +
/// ticker + header. Clamped so at least a usable list
/// height remains above the bottom bar.
pub fn picker_top_y(header_bottom: f32, screen_h: f32) -> f32 {
    let want = if header_bottom > 0.0 {
        header_bottom + 8.0
    } else {
        158.0
    };
    want.min((screen_h - 360.0).max(96.0))
}

/// Wall cell cursor movement (2.9.2): arrows always select cells.
/// Left/right walk the ranked pool and wrap at the ends; up/down
/// move one visual row and wrap within the same column. The caller
/// follows `cursor / cells_per_page` so crossing a page boundary
/// flips the visible page instead of leaving the cursor off-screen.
pub fn move_wall_cursor(cursor: usize, pool: usize, cols: usize, dx: i32, dy: i32) -> usize {
    if pool == 0 {
        return 0;
    }
    let cursor = cursor.min(pool - 1);
    let cols = cols.max(1);
    if dx != 0 {
        return (cursor as i32 + dx).rem_euclid(pool as i32) as usize;
    }
    if dy > 0 {
        let next = cursor + cols;
        if next < pool {
            next
        } else {
            cursor % cols
        }
    } else if dy < 0 {
        if cursor >= cols {
            cursor - cols
        } else {
            // Bottom cell in the same column (pool may be ragged).
            let mut next = cursor;
            while next + cols < pool {
                next += cols;
            }
            next
        }
    } else {
        cursor
    }
}

/// Function-first letter keys (2.9.2). A lone function letter runs
/// its command; a second letter inside the short window turns the
/// pair into a full-market search instead. Non-function letters
/// open search immediately, so BT is just B opening search and T
/// typing into its box; LT/LB etc. need the pending window because
/// L alone is a command. 280ms is long enough for a deliberate
/// two-letter burst and short enough that L/M/P/T/G do not feel
/// stuck when pressed alone.
pub const LETTER_SEARCH_WINDOW_MS: u64 = 280;
pub fn is_function_letter(c: char) -> bool {
    matches!(c.to_ascii_lowercase(), 'l' | 'm' | 'p' | 't' | 'g' | 'f')
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LetterKeyOutcome {
    Pending(char),
    Search(String),
}
pub fn classify_first_letter(c: char) -> LetterKeyOutcome {
    if is_function_letter(c) {
        LetterKeyOutcome::Pending(c)
    } else {
        LetterKeyOutcome::Search(c.to_string())
    }
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PendingLetterOutcome {
    Wait,
    Function(char),
    Search(String),
}
pub fn resolve_pending_letter(
    first: char,
    second: Option<char>,
    elapsed_ms: u64,
) -> PendingLetterOutcome {
    match second {
        Some(second) if elapsed_ms <= LETTER_SEARCH_WINDOW_MS => {
            PendingLetterOutcome::Search(format!("{first}{second}"))
        }
        Some(_) => PendingLetterOutcome::Function(first),
        None if elapsed_ms > LETTER_SEARCH_WINDOW_MS => {
            PendingLetterOutcome::Function(first)
        }
        None => PendingLetterOutcome::Wait,
    }
}



#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::*;

    #[test]
    fn tab_cycles_sidebar_pages_directly() {
        let o = SidebarItem::DEFAULT_ORDER;
        // Forward (2.10.51, tab 2): Wall -> Grid Ripple ->
        // List -> Single -> Settings -> Wall.
        assert_eq!(tab_cycle_page(&o, TabPage::Wall, 1), TabPage::Ripple);
        assert_eq!(tab_cycle_page(&o, TabPage::Ripple, 1), TabPage::List);
        assert_eq!(tab_cycle_page(&o, TabPage::List, 1), TabPage::Single);
        assert_eq!(tab_cycle_page(&o, TabPage::Single, 1), TabPage::Settings);
        assert_eq!(tab_cycle_page(&o, TabPage::Settings, 1), TabPage::Wall);
        // Shift+Tab backwards, closed loop both ways.
        assert_eq!(tab_cycle_page(&o, TabPage::Wall, -1), TabPage::Settings);
        assert_eq!(tab_cycle_page(&o, TabPage::Settings, -1), TabPage::Single);
        assert_eq!(tab_cycle_page(&o, TabPage::Single, -1), TabPage::List);
        assert_eq!(tab_cycle_page(&o, TabPage::List, -1), TabPage::Ripple);
        assert_eq!(tab_cycle_page(&o, TabPage::Ripple, -1), TabPage::Wall);
        let mut p = TabPage::Wall;
        for _ in 0..5 { p = tab_cycle_page(&o, p, 1); }
        assert_eq!(p, TabPage::Wall);
        // User drag order is followed; Mini never enters the cycle.
        let custom = [SidebarItem::Single, SidebarItem::Mini,
                      SidebarItem::Wall, SidebarItem::Ripple, SidebarItem::List];
        assert_eq!(tab_cycle_page(&custom, TabPage::Single, 1), TabPage::Wall);
        assert_eq!(tab_cycle_page(&custom, TabPage::List, 1), TabPage::Settings);
        assert_eq!(tab_cycle_page(&custom, TabPage::Wall, -1), TabPage::Single);
        assert_eq!(tab_cycle_page(&custom, TabPage::Wall, 1), TabPage::Ripple);
    }

    #[test]
    fn wheel_steps_stop_at_ends() {
        // Sidebar wheel (2.9.17): ends stop, Tab still cycles.
        let o = SidebarItem::DEFAULT_ORDER;
        assert_eq!(tab_step_page(&o, TabPage::Wall, -1), TabPage::Wall);
        assert_eq!(tab_step_page(&o, TabPage::Settings, 1), TabPage::Settings);
        assert_eq!(tab_step_page(&o, TabPage::Wall, 1), TabPage::Ripple);
        assert_eq!(tab_step_page(&o, TabPage::Ripple, 1), TabPage::List);
        assert_eq!(tab_step_page(&o, TabPage::Ripple, -1), TabPage::Wall);
        assert_eq!(tab_step_page(&o, TabPage::Settings, -1), TabPage::Single);
        // Grid stepped: 24 -> 1 -> 4 -> 8, both ends stop.
        assert_eq!(GridMode::Wall24.stepped(-1), GridMode::Wall24);
        assert_eq!(GridMode::Wall24.stepped(1), GridMode::Single1);
        assert_eq!(GridMode::Grid2x4.stepped(1), GridMode::Grid2x4);
        assert_eq!(GridMode::Grid2x4.stepped(-1), GridMode::Grid2x2);
        assert_eq!(GridMode::Wall24.stepped(99), GridMode::Grid2x4);
        // Smooth wheel (2.10.23): small per-frame deltas add
        // up to a step; a big flick emits whole steps and
        // keeps the remainder; reverse travel unwinds it.
        let (s, r) = wheel_steps(0.0, 13.0, 40.0);
        assert_eq!((s, r), (0, 13.0));
        let (s, r) = wheel_steps(r, 13.0, 40.0);
        assert_eq!((s, r), (0, 26.0));
        let (s, r) = wheel_steps(r, 14.0, 40.0);
        assert_eq!((s, r), (1, 0.0));
        assert_eq!(wheel_steps(0.0, 95.0, 40.0), (2, 15.0));
        assert_eq!(wheel_steps(15.0, -55.0, 40.0), (-1, 0.0));
        assert_eq!(wheel_steps(0.0, -39.0, 40.0), (0, -39.0));
    }

    #[test]
    fn dock_wheel_one_notch_one_coin() {
        // One Windows notch = 120 points: exactly 1 coin.
        assert_eq!(dock_wheel_coin_steps(0.0, -120.0), (1, 0.0));
        assert_eq!(dock_wheel_coin_steps(0.0, 120.0), (-1, 0.0));
        // Smooth-delta spread over frames accumulates.
        let (s1, r1) = dock_wheel_coin_steps(0.0, -40.0);
        let (s2, r2) = dock_wheel_coin_steps(r1, -40.0);
        let (s3, r3) = dock_wheel_coin_steps(r2, -40.0);
        assert_eq!((s1, s2, s3, r3), (0, 0, 1, 0.0));
        // A huge burst caps at 3 and drops the excess:
        // never runs to the pool end in one gesture.
        assert_eq!(dock_wheel_coin_steps(0.0, -10000.0), (3, -40.0));
        assert_eq!(dock_wheel_coin_steps(0.0, 10000.0).0, -3);
        // Direction reversal cancels the remainder first.
        assert_eq!(dock_wheel_coin_steps(-100.0, 100.0), (0, 0.0));
    }

    #[test]
    fn dock_wheel_ends_stop_and_no_teleport() {
        // Wheel path never wraps at either end.
        assert_eq!(mini_next_idx(Some(0), 48, -1, false), Some(0));
        assert_eq!(mini_next_idx(Some(47), 48, 1, false), Some(47));
        assert_eq!(mini_next_idx(Some(10), 48, 1, false), Some(11));
        // Current coin outside pool: enter at head, never
        // teleport to the last coin (the reported bug).
        assert_eq!(mini_next_idx(None, 48, -1, false), Some(0));
        assert_eq!(mini_next_idx(None, 48, 1, false), Some(0));
        // Carousel still wraps.
        assert_eq!(mini_next_idx(Some(47), 48, 1, true), Some(0));
    }

    #[test]
    fn version_fx_clears_on_completion_and_release() {
        assert_eq!(firework_fade(0.0), 1.0);
        assert_eq!(firework_fade(0.62), 1.0);
        assert!(firework_fade(0.75) > 0.0 && firework_fade(0.75) < 1.0);
        assert_eq!(firework_fade(0.88), 0.0);
        assert_eq!(firework_fade(1.0), 0.0);
        // Checking completes -> clean repaint owed.
        assert!(fx_clear_repaint_needed(true, false, false, false, false, false));
        // Hold released -> clean repaint owed.
        assert!(fx_clear_repaint_needed(false, false, true, false, false, false));
        // Firework cleared -> clean repaint owed.
        assert!(fx_clear_repaint_needed(false, false, false, false, true, false));
        // Effects turning on / staying on owe nothing.
        assert!(!fx_clear_repaint_needed(false, true, false, true, false, true));
        assert!(!fx_clear_repaint_needed(true, true, true, true, true, true));
        assert!(!fx_clear_repaint_needed(false, false, false, false, false, false));
    }

    #[test]
    fn sidebar_focus_isolates_global_keys() {
        for k in ["up", "down", "enter", "tab", "esc"] {
            assert!(sidebar_focus_allows(k), "{k} must work in sidebar");
        }
        for k in ["left", "right", "1", "2", "3", "4", "space",
                  "f1", "f2", "f3", "f4", "l", "m", "p", "t", "g",
                  "letter", "search"] {
            assert!(!sidebar_focus_allows(k),
                "{k} must not leak through sidebar focus");
        }
    }

    #[test]
    fn esc_short_vs_long_press() {
        assert_eq!(classify_esc(0, false), EscGesture::Pending);
        assert_eq!(classify_esc(120, true), EscGesture::ShortTap);
        assert_eq!(classify_esc(399, true), EscGesture::ShortTap);
        assert_eq!(classify_esc(400, false), EscGesture::LongPress);
        assert_eq!(classify_esc(900, true), EscGesture::LongPress);
    }


    #[test]
    fn tab_short_vs_long_press() {
        assert_eq!(classify_tab(0,false), TabGesture::Pending);
        assert_eq!(classify_tab(120,true), TabGesture::ShortTap);
        assert_eq!(classify_tab(399,true), TabGesture::ShortTap);
        assert_eq!(classify_tab(400,false), TabGesture::LongPress);
        assert_eq!(classify_tab(900,true), TabGesture::LongPress);
    }
    #[test]
    fn sidebar_order_parse_move_and_settings_pinned_out() {
        assert_eq!(parse_sidebar_order(""), SidebarItem::DEFAULT_ORDER.to_vec());
        // legacy order with settings in the middle: settings drops
        // out (pinned bottom), the rest keeps the user's order
        // Ripple (2.10.51) is inserted at tab 2 in a stored
        // pre-Ripple order, the rest keeps the user's order.
        assert_eq!(parse_sidebar_order("list,wall,settings,shortcuts,mini"),
            vec![SidebarItem::List,SidebarItem::Ripple,SidebarItem::Wall,
                 SidebarItem::Mini,SidebarItem::Single]);
        // Removed pages (2.10.50): stored data/smart entries
        // drop out, never crash, never re-enter.
        assert_eq!(parse_sidebar_order("wall,data,smart,list"),
            vec![SidebarItem::Wall,SidebarItem::Ripple,SidebarItem::List,
                 SidebarItem::Single,SidebarItem::Mini]);
        // junk + duplicates tolerated, nothing lost
        let o=parse_sidebar_order("junk,mini,mini,wall");
        assert_eq!(o.len(),5);
        assert_eq!(o[0],SidebarItem::Mini);
        assert_eq!(parse_sidebar_order(&sidebar_order_key(&o)),o);
        let mut o=SidebarItem::DEFAULT_ORDER.to_vec();
        move_sidebar_item(&mut o,0,2);
        assert_eq!(o[2],SidebarItem::Wall);
        move_sidebar_item(&mut o,4,0);
        assert_eq!(o[0],SidebarItem::Mini);
        move_sidebar_item(&mut o,99,0); // no panic
        assert_eq!(o.len(),5);
    }
    #[test]
    fn wall_cursor_arrows_wrap_and_cross_pages() {
        // 24 pool, 6 cols: right/left wrap the ranked pool.
        assert_eq!(move_wall_cursor(0, 24, 6, 1, 0), 1);
        assert_eq!(move_wall_cursor(0, 24, 6, -1, 0), 23);
        assert_eq!(move_wall_cursor(23, 24, 6, 1, 0), 0);
        // Down/up move a visual row and wrap in-column.
        assert_eq!(move_wall_cursor(0, 24, 6, 0, 1), 6);
        assert_eq!(move_wall_cursor(18, 24, 6, 0, 1), 0);
        assert_eq!(move_wall_cursor(5, 24, 6, 0, -1), 23);
        assert_eq!(move_wall_cursor(23, 24, 6, 0, -1), 17);
        // Paged grids: 2x2 cursor crosses page 0 -> page 1 at 3->4,
        // 1-cell grid right/down both advance one coin.
        assert_eq!(move_wall_cursor(3, 24, 2, 1, 0), 4);
        assert_eq!(move_wall_cursor(3, 24, 2, 0, 1), 5);
        assert_eq!(move_wall_cursor(0, 24, 1, 0, 1), 1);
        assert_eq!(move_wall_cursor(9, 0, 6, 1, 0), 0);
    }
    #[test]
    fn wall_selection_frame_needs_input() {
        // No input yet: no frame (2.10.24).
        assert_eq!(wall_selection_alpha(None), 0.0);
        // Fresh input and through the hold: full frame.
        assert_eq!(wall_selection_alpha(Some(0.0)), 1.0);
        assert_eq!(wall_selection_alpha(Some(2.2)), 1.0);
        // Fading, then gone 2.5s after last input.
        let mid = wall_selection_alpha(Some(2.35));
        assert!(mid > 0.4 && mid < 0.6, "mid fade {mid}");
        assert_eq!(wall_selection_alpha(Some(2.5)), 0.0);
        assert_eq!(wall_selection_alpha(Some(60.0)), 0.0);
    }

    #[test]
    fn t_and_g_cycles_are_closed() {
        // T steps through every TF and clamps at 1d (2.9.13,
        // no wrap); Shift+T is the inverse step.
        let mut tf = TIMEFRAMES[0];
        for _ in 0..TIMEFRAMES.len() {
            tf = cycle_tf(tf, 1);
        }
        assert_eq!(tf, TIMEFRAMES[TIMEFRAMES.len() - 1]);
        assert_eq!(cycle_tf(cycle_tf("15m", 1), -1), "15m");
        // G cycles 24 -> 1 -> 2x2 -> 2x4 -> 24.
        assert_eq!(GridMode::Wall24.next(), GridMode::Single1);
        assert_eq!(GridMode::Single1.next(), GridMode::Grid2x2);
        assert_eq!(GridMode::Grid2x2.next(), GridMode::Grid2x4);
        assert_eq!(GridMode::Grid2x4.next(), GridMode::Wall24);
        assert_eq!(GridMode::Wall24.next().prev(), GridMode::Wall24);
    }

    #[test]
    fn function_first_then_second_letter_searches() {
        for c in ['l', 'm', 'p', 't', 'g', 'f', 'L', 'T', 'G', 'F'] {
            assert_eq!(classify_first_letter(c), LetterKeyOutcome::Pending(c));
        }
        assert_eq!(
            classify_first_letter('b'),
            LetterKeyOutcome::Search("b".into())
        );
        // Fast second letter cancels the function: LT searches LT.
        assert_eq!(
            resolve_pending_letter('l', Some('t'), 80),
            PendingLetterOutcome::Search("lt".into())
        );
        assert_eq!(
            resolve_pending_letter('t', Some('x'), LETTER_SEARCH_WINDOW_MS),
            PendingLetterOutcome::Search("tx".into())
        );
        // Lone function letter fires after the window; a late
        // second letter is a fresh key, not search.
        assert_eq!(
            resolve_pending_letter('g', None, LETTER_SEARCH_WINDOW_MS),
            PendingLetterOutcome::Wait
        );
        assert_eq!(
            resolve_pending_letter('g', None, LETTER_SEARCH_WINDOW_MS + 1),
            PendingLetterOutcome::Function('g')
        );
        assert_eq!(
            resolve_pending_letter('g', Some('b'), LETTER_SEARCH_WINDOW_MS + 1),
            PendingLetterOutcome::Function('g')
        );
    }

    #[test]
    fn esc_always_unwinds_one_layer() {
        // Picker beats focus beats page.
        assert_eq!(esc_action(Panel::Picker, true, false), EscAction::ClosePicker);
        assert_eq!(esc_action(Panel::None, true, false), EscAction::BlurFocus);
        assert_eq!(esc_action(Panel::None, false, false), EscAction::BackToWall);
        assert_eq!(esc_action(Panel::None, false, true), EscAction::None);
    }

    #[test]
    fn tooltip_suppressed_while_layer_open() {
        // 2.10.30: any floating layer suppresses the
        // underlying tooltip; none open = tooltip shows.
        assert!(!tooltip_suppressed(false, false, false, false, false));
        assert!(tooltip_suppressed(true, false, false, false, false), "picker");
        assert!(tooltip_suppressed(false, true, false, false, false), "header menu");
        assert!(tooltip_suppressed(false, false, true, false, false), "cheatsheet");
        assert!(tooltip_suppressed(false, false, false, true, false), "settings dropdown");
        assert!(tooltip_suppressed(false, false, false, false, true), "context menu");
    }
    #[test]
    fn picker_hover_release_needs_arming() {
        // Not armed (keyboard/click open, pointer never
        // inside): moving in the main area never closes.
        assert!(!picker_hover_release(false, false, false));
        assert!(!picker_hover_release(false, true, false));
        // Armed + still inside: stays.
        assert!(!picker_hover_release(true, true, false));
        // Armed + moved out to header/main: releases.
        assert!(picker_hover_release(true, false, false));
        // Context menu from a picker row holds it open.
        assert!(!picker_hover_release(true, false, true));
    }
    #[test]
    fn picker_opens_below_header() {
        // Below the measured header bottom (+8 gap), so
        // Market/TF row is never covered.
        assert_eq!(picker_top_y(150.0, 900.0), 158.0);
        assert_eq!(picker_top_y(118.0, 900.0), 126.0);
        // Before the first header frame: fallback.
        assert_eq!(picker_top_y(0.0, 900.0), 158.0);
        // Short window: clamped so a usable list remains.
        assert_eq!(picker_top_y(150.0, 640.0), 158.0);
        assert!(picker_top_y(400.0, 640.0) <= 280.0);
    }

}
