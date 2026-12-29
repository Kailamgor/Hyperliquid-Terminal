//! Frame keyboard/input handling (split from frame.rs in 2.10.42; behaviour unchanged).

use crate::*;

impl App {
    pub(crate) fn frame_keyboard(&mut self, ctx: &egui::Context) {
        // Keyboard (2.9.2 final map, not while typing in an input):
        //   Wall   arrows select cell, Enter opens Single,
        //          T TF (Shift+T back), G grid (Shift+G back)
        //   Single Left/Right coin, Up/Down shown tier, T TF, P pause
        //   List   Up/Down row, Enter opens Single, T TF, L back
        //   1/2/3/4 HL/Crypto/xyz/watch picker, F1-F5 modes,
        //   L Wall/List, Space/M mini, Tab Wall/List/Single/Settings,
        //   hold Tab
        //   cheatsheet, Esc Esc Wall. Arrows never change TF;
        //   wall points = wheel / toolbar ▲▼ / side wheel.
        //   Letters: function-first (L/M/P/T/G alone run after a
        //   280ms window; a second letter inside it searches the
        //   pair), other letters search immediately.
        // Picker click-outside close (2.9.3): clicking anywhere
        // outside the search panel dismisses it and the click is
        // consumed so it cannot hit buttons underneath. The
        // opening click is ignored via panel_opened_at.
        if self.picker_open.is_some()
            && self.panel_opened_at.elapsed() > Duration::from_millis(250)
        {
            let outside_click = ctx.input(|i| {
                i.pointer.button_pressed(egui::PointerButton::Primary)
                    && i.pointer.interact_pos()
                        .map(|p| self.picker_rect
                            .map(|r| !r.contains(p)).unwrap_or(false))
                        .unwrap_or(false)
            });
            if outside_click {
                self.close_panels();
                self.text_input_focused = false;
                ctx.input_mut(|i| {
                    i.events.retain(|e| !matches!(e,
                        egui::Event::PointerButton {
                            button: egui::PointerButton::Primary,
                            pressed: true, ..
                        }));
                });
            }
        }
        // Settings leave popup removed (2.10.23 immediate
        // apply): no popup keys, leaving never asks.
        // Ctrl+Esc Settings shortcut cancelled
        // (2.10.50, Yip: 取消): Settings opens via
        // sidebar / F5 / Tab cycle / hold Esc. Ctrl+Esc
        // now does nothing in-app (and Windows keeps it
        // for the Start menu).
        // Settings shortcuts (2.10.23): Tab / F1-F5 / Esc
        // leave directly (edits already applied); letter
        // search and 1-4 picker stay off on this page so
        // typing cannot open panels over the controls.
        // Esc gesture (2.9.3): short tap unwinds one layer on
        // release, Esc Esc (two short taps within 600ms) lands
        // on Wall, long press >=400ms opens Settings and the
        // release afterwards does not unwind anything.
        let sidebar_focus = self.focus_zone == Some(FocusZone::Sidebar);
        let esc_down = ctx.input(|i| i.key_down(egui::Key::Escape));
        if esc_down && self.esc_down_at.is_none() {
            self.esc_down_at = Some(Instant::now());
            self.esc_long_fired = false;
        }
        let mut short_esc = false;
        let mut esc_esc_handled = false;
        if let Some(since) = self.esc_down_at {
            let held = since.elapsed().as_millis() as u64;
            match classify_esc(held, !esc_down) {
                EscGesture::LongPress => {
                    if !self.esc_long_fired {
                        self.esc_long_fired = true;
                        self.close_panels();
                        self.focus_zone = None;
                        self.cheatsheet = false;
                        self.pending_letter = None;
                        self.last_esc_at = None;
                        self.switch_view(View::Settings);
                    }
                    if !esc_down {
                        self.esc_down_at = None;
                        self.esc_long_fired = false;
                    }
                    esc_esc_handled = true;
                }
                EscGesture::ShortTap => {
                    short_esc = true;
                    self.esc_down_at = None;
                }
                EscGesture::Pending => {
                    ctx.request_repaint_after(Duration::from_millis(50));
                    esc_esc_handled = true;
                }
            }
        }
        if short_esc {
            if self.last_esc_at.map(|at| at.elapsed() <= Duration::from_millis(600)).unwrap_or(false) {
                self.close_panels();
                self.focus_zone = None;
                self.cheatsheet = false;
                self.pending_letter = None;
                self.switch_view(View::Wall);
                self.last_esc_at = None;
                esc_esc_handled = true;
            } else {
                self.last_esc_at = Some(Instant::now());
            }
        }
        // Letter keys (2.9.2): function-first with search burst.
        if !esc_esc_handled && !sidebar_focus && self.picker_open.is_none()
            && !self.text_input_focused && self.view != View::Settings
        {
            let typed: Vec<char> = ctx.input(|i| {
                i.events.iter().flat_map(|e| match e {
                    egui::Event::Text(s) => s.chars()
                        .filter(|c| c.is_ascii_alphabetic())
                        .collect::<Vec<_>>(),
                    _ => Vec::new(),
                }).collect()
            });
            let shift = ctx.input(|i| i.modifiers.shift);
            let first_typed = typed.first().copied();
            let mut rest = typed.into_iter();
            // Resolve a pending function letter first.
            if let Some((first, first_shift, at)) = self.pending_letter {
                let elapsed = at.elapsed().as_millis() as u64;
                match resolve_pending_letter(first, first_typed, elapsed) {
                    PendingLetterOutcome::Search(q) => {
                        rest.next();
                        let tail: String = rest.by_ref().collect();
                        self.open_search(format!("{q}{tail}"));
                    }
                    PendingLetterOutcome::Function(c) => {
                        self.pending_letter = None;
                        self.execute_function_letter(ctx, c, first_shift);
                    }
                    PendingLetterOutcome::Wait => {
                        ctx.request_repaint_after(Duration::from_millis(30));
                    }
                }
            }
            if self.pending_letter.is_none() && self.picker_open.is_none() {
                if let Some(c) = rest.next() {
                    match classify_first_letter(c) {
                        LetterKeyOutcome::Search(q) => {
                            let tail: String = rest.by_ref().collect();
                            self.open_search(format!("{q}{tail}"));
                        }
                        LetterKeyOutcome::Pending(first) => {
                            let tail: String = rest.by_ref().collect();
                            if tail.is_empty() {
                                self.pending_letter = Some((first, shift, Instant::now()));
                                ctx.request_repaint_after(Duration::from_millis(30));
                            } else {
                                // Two letters in one frame = search.
                                self.open_search(format!("{first}{tail}"));
                            }
                        }
                    }
                }
            }
        } else if sidebar_focus || self.picker_open.is_some()
            || self.text_input_focused {
            self.pending_letter = None;
        }
        if esc_esc_handled {
            // skip the rest of keyboard handling this frame
        } else if self.picker_open.is_some() {
            // Picker keyboard: Up/Down move the highlight (clamped
            // at both ends, list scrolls to follow), Enter opens
            // the highlighted coin's K-Line, Esc closes back to the
            // page underneath, 1/2/3 switch the list's market.
            // Works while typing in the search box too; while the
            // picker is open Up/Down never jump point tiers and
            // Enter opens the coin (grid is G).
            let pressed = |k: egui::Key| ctx.input(|i| i.key_pressed(k));
            if short_esc {
                self.picker_open = None;
                self.picker_query.clear();
                self.picker_sel = 0;
            } else if pressed(egui::Key::ArrowDown) {
                let n = self.picker_filtered_coins().len();
                if n > 0 && self.picker_sel + 1 < n {
                    self.picker_sel += 1;
                    self.picker_scroll_to_sel = true;
                }
            } else if pressed(egui::Key::ArrowUp) {
                if self.picker_sel > 0 {
                    self.picker_sel -= 1;
                    self.picker_scroll_to_sel = true;
                }
            } else if pressed(egui::Key::Enter) {
                let coins = self.picker_filtered_coins();
                if let (Some(scope), Some(coin)) =
                    (self.picker_open, coins.get(self.picker_sel).cloned())
                {
                    self.pick_coin(scope, coin);
                }
            } else if !self.text_input_focused || self.picker_query.is_empty() {
                // 1/2/3 switch market; with text in the search box
                // digits type into the search instead.
                for (key, scope) in [
                    (egui::Key::Num1, Scope::Hl),
                    (egui::Key::Num2, Scope::Crypto),
                    (egui::Key::Num3, Scope::Xyz),
                ] {
                    if pressed(key) {
                        self.toggle_picker(scope);
                    }
                }
                if pressed(egui::Key::Num4) {
                    self.toggle_watch_picker();
                }
            }
        } else if !self.text_input_focused {
            let pressed = |k: egui::Key| ctx.input(|i| i.key_pressed(k));
            let shift = ctx.input(|i| i.modifiers.shift);
            // ---- RPG focus loop (2.9): Tab cycles zones
            // Sidebar -> Market -> TF -> Points/Grid -> Main ->
            // Sidebar (Shift+Tab backwards). Until Tab first
            // activates it, every legacy key is untouched. While
            // active, arrows/Enter act on the focused zone:
            //   Sidebar  Up/Down pick item, Enter activate
            //   Market   Left/Right switch market, Enter picker
            //   TF       Left/Right cycle TF, Enter -> Main
            //   Points   Up/Down tier, Left/Right grid, Enter grid/pause
            //   Main     Wall arrows move cell cursor, Enter opens
            //            Single; List Up/Down row, Enter opens;
            //            Single Left/Right coin, Up/Down shown
            // Enter adjudication (2.9.2): Wall cell / List row =
            // open Single; grid is G, TF is T, arrows select.
            // Esc unwinds one layer: panel > picker > focus > page.
            // Long-press Tab (2.9.1): hold >=400ms shows the
            // cheatsheet overlay while held (release hides it);
            // a short tap cycles the focus loop on release, so
            // short taps are not delayed waiting to decide.
            if self.current_panel() == Panel::None {
                let tab_down = ctx.input(|i| i.key_down(egui::Key::Tab));
                if tab_down && self.tab_down_at.is_none() {
                    self.tab_down_at = Some(Instant::now());
                    self.tab_shift = shift;
                }
                if let Some(since) = self.tab_down_at {
                    let held = since.elapsed().as_millis() as u64;
                    match classify_tab(held, !tab_down) {
                        TabGesture::LongPress => {
                            // Cheatsheet on every page,
                            // Settings included (2.10.23).
                            self.cheatsheet = tab_down;
                            if !tab_down {
                                self.tab_down_at = None;
                            }
                        }
                        TabGesture::ShortTap => {
                            // Tab directly cycles sidebar pages
                            // (2.9.6; 2.10.22 Settings removed):
                            // Wall -> List -> Single -> Wall
                            // (sidebar drag order, Mini skipped);
                            // Shift+Tab backwards. Settings is
                            // F5 / sidebar click.
                            // One tap switches page at once —
                            // no sidebar-focus/Enter step.
                            if !self.mini {
                                let cur = match self.view {
                                    View::Wall => TabPage::Wall,
                                    View::Ripple => TabPage::Ripple,
                                    View::List => TabPage::List,
                                    View::Focus => TabPage::Single,
                                    View::Settings => TabPage::Settings,
                                };
                                let dir = if self.tab_shift { -1 } else { 1 };
                                // Tab LOOP wraps (2.9.23 fix: the
                                // 2.9.17 wheel ends-stop step was
                                // reused here and killed the loop
                                // at Settings / Shift+Tab at Wall).
                                let next = tab_cycle_page(
                                    &self.settings.sidebar_order, cur, dir);
                                self.focus_zone = None;
                                // Sidebar rows: 3 drag modes,
                                // Settings (2.10.50).
                                let mode_pos = |item: SidebarItem| {
                                    self.settings.sidebar_order.iter()
                                        .filter(|i| !matches!(i, SidebarItem::Mini))
                                        .position(|i| *i == item).unwrap_or(0)
                                };
                                self.sidebar_sel = match next {
                                    TabPage::Settings => 4,
                                    TabPage::Wall => mode_pos(SidebarItem::Wall),
                                    TabPage::Ripple => mode_pos(SidebarItem::Ripple),
                                    TabPage::List => mode_pos(SidebarItem::List),
                                    TabPage::Single => mode_pos(SidebarItem::Single),
                                };
                                self.switch_view(match next {
                                    TabPage::Wall => View::Wall,
                                    TabPage::Ripple => View::Ripple,
                                    TabPage::List => View::List,
                                    TabPage::Single => View::Focus,
                                    TabPage::Settings => View::Settings,
                                });
                            }
                            self.tab_down_at = None;
                        }
                        TabGesture::Pending => {
                            ctx.request_repaint_after(Duration::from_millis(50));
                        }
                    }
                }
            } else {
                self.tab_down_at = None;
                self.cheatsheet = false;
            }
            let focus = self.focus_zone;
            let mut consumed = false;
            if let Some(zone) = focus {
                let (up, down, left, right, enter) = (
                    pressed(egui::Key::ArrowUp),
                    pressed(egui::Key::ArrowDown),
                    pressed(egui::Key::ArrowLeft),
                    pressed(egui::Key::ArrowRight),
                    pressed(egui::Key::Enter),
                );
                if up || down || left || right || enter {
                    consumed = true;
                    match zone {
                        FocusZone::Sidebar => {
                            if down {
                                self.sidebar_sel = (self.sidebar_sel + 1) % 5;
                            } else if up {
                                self.sidebar_sel = (self.sidebar_sel + 4) % 5;
                            } else if enter {
                                // Rows: drag modes, Settings
                                // pinned bottom (2.10.50).
                                if self.sidebar_sel >= 4 {
                                    self.switch_view(View::Settings);
                                } else {
                                    let modes: Vec<SidebarItem> = self.settings.sidebar_order.iter()
                                        .copied()
                                        .filter(|i| !matches!(i, SidebarItem::Mini))
                                        .collect();
                                    match modes.get(self.sidebar_sel) {
                                        Some(SidebarItem::Wall) => self.switch_view(View::Wall),
                                        Some(SidebarItem::Ripple) => self.switch_view(View::Ripple),
                                        Some(SidebarItem::List) => self.switch_view(View::List),
                                        Some(SidebarItem::Single) => self.switch_view(View::Focus),
                                        _ => {}
                                    }
                                }
                            }
                        }
                        FocusZone::Market => {
                            if left || right {
                                let dir = if right { 1 } else { -1 };
                                let idx = (self.scope.index() as i32 + dir).clamp(0, 2) as usize;
                                let scope = Scope::ALL[idx];
                                if scope != self.scope {
                                    self.scope = scope;
                                    self.top48_scope = scope;
                                    self.pinned_focus_coin = None;
                                    self.on_scope_or_tf_changed();
                                }
                            } else if enter {
                                let scope = self.scope;
                                self.toggle_picker(scope);
                            }
                        }
                        FocusZone::Timeframe => {
                            if left || right {
                                let tf = cycle_tf(&self.tf, if right { 1 } else { -1 });
                                self.set_tf(tf);
                            } else if enter {
                                self.focus_zone = Some(FocusZone::Main);
                            }
                        }
                        FocusZone::PointsGrid => {
                            if up || down {
                                let dir = if up { 1 } else { -1 };
                                if self.view == View::Focus {
                                    self.chart_view.visible = cycle_points(
                                        clamp_points(self.chart_view.visible),
                                        dir,
                                    );
                                    self.chart_view.offset = 0;
                                } else {
                                    let pts = cycle_points(self.settings.points, dir);
                                    self.set_points(pts);
                                }
                            } else if left || right {
                                if self.view == View::Wall {
                                    let mut mode = self.effective_grid();
                                    mode = mode.stepped(if right { 1 } else { -1 });
                                    self.settings.grid_mode = mode;
                                    self.settings.save(&self.db);
                                    self.grid_page = 0;
                                    self.page_started = Instant::now();
                                }
                            }
                        }
                        FocusZone::Main => match self.view {
                            View::Wall => {
                                let pool = self.markets.len();
                                let cols = self.wall_cols.max(1);
                                let (dx, dy) = if right { (1, 0) }
                                    else if left { (-1, 0) }
                                    else if down { (0, 1) }
                                    else if up { (0, -1) }
                                    else { (0, 0) };
                                if dx != 0 || dy != 0 {
                                    self.wall_cursor =
                                        move_wall_cursor(self.wall_cursor, pool, cols, dx, dy);
                                    // Header follows the cursor (2.9.16).
                                    if self.wall_cursor < self.markets.len() {
                                        self.focus_idx = self.wall_cursor;
                                        self.pinned_focus_coin = None;
                                    }
                                } else if enter {
                                    if self.wall_cursor < self.markets.len() {
                                        self.pinned_focus_coin = None;
                                        self.focus_idx = self.wall_cursor;
                                        self.switch_view(View::Focus);
                                        self.chart_view.offset = 0; // keep user candle count (2.9.3)
                                    }
                                }
                                // Keep the cursor's page on screen.
                                let mode = self.effective_grid();
                                self.grid_page = self.wall_cursor / mode.cells().max(1);
                                self.page_started = Instant::now();
                            }
                            View::Ripple => {
                                let (dx, dy) = if right { (1, 0) }
                                    else if left { (-1, 0) }
                                    else if down { (0, 1) }
                                    else if up { (0, -1) }
                                    else { (0, 0) };
                                self.ripple_key_move(dx, dy, enter);
                            }
                            View::List => {
                                let scope = if self.list_watch_tab {
                                    None
                                } else {
                                    Some(self.top48_scope)
                                };
                                let (items, _) =
                                    self.list_rows(scope, &self.top48_query.clone());
                                if down && self.list_sel + 1 < items.len() {
                                    self.list_sel += 1;
                                    self.list_scroll_to_sel = true;
                                } else if up && self.list_sel > 0 {
                                    self.list_sel -= 1;
                                    self.list_scroll_to_sel = true;
                                } else if enter {
                                    if let Some(item) = items.get(self.list_sel) {
                                        let coin = item.market.coin.clone();
                                        let src = item.source;
                                        self.handle_row_action(
                                            Some(RowAction::Pick(coin, src)),
                                            src,
                                        );
                                    }
                                }
                            }
                            View::Focus => {
                                if left || right {
                                    // Full ranking (2.9.22), not Top 24.
                                    self.step_focus_full_rank(
                                        if right { 1 } else { -1 });
                                } else if up || down {
                                    self.chart_view.visible = cycle_points(
                                        clamp_points(self.chart_view.visible),
                                        if up { 1 } else { -1 },
                                    );
                                    self.chart_view.offset = 0;
                                }
                            }
                            View::Settings => {}
                        },
                    }
                }
            }
            // Sidebar focus isolation (2.9.3): only Up/Down,
            // Enter, Tab, Esc (and hold-Tab cheatsheet) act;
            // 1-4, F1-F5, Space, letters never leak through.
            debug_assert!(!sidebar_focus || sidebar_focus_allows("tab"));
            if !sidebar_focus {
                // 1/2/3/4 per view (2.9.7, user-set):
                //   Wall   switch the Wall market / watchlist
                //          pool directly, NO picker menu
                //   List   switch the List's own tabs
                //   Single open the coin picker list (as before)
                //   Settings: picker as before
                let in_list = self.view == View::List && self.picker_open.is_none();
                // Grid Ripple is Wall-configured (2.10.51):
                // 1/2/3/4 switch scope/watchlist directly,
                // the pool re-ranks inside the new scope.
                let in_wall = matches!(self.view, View::Wall | View::Ripple)
                    && self.picker_open.is_none();
                for (key, scope) in [
                    (egui::Key::Num1, Scope::Hl),
                    (egui::Key::Num2, Scope::Crypto),
                    (egui::Key::Num3, Scope::Xyz),
                ] {
                    if pressed(key) {
                        if self.view == View::Ripple && scope == Scope::Hl {
                            // No HL combined pool on Grid
                            // Ripple (2.10.51): 1 does not
                            // silently jump to a scope the
                            // top selector does not show.
                            self.status_msg =
                                if self.settings.lang == Lang::Zh {
                                    "漣漪格冇 HL 合併池，用 2/3/4".to_string()
                                } else {
                                    "Grid Ripple has no HL combined pool - use 2/3/4"
                                        .to_string()
                                };
                        } else if in_list {
                            self.top48_scope = scope;
                            self.list_watch_tab = false;
                            self.list_sel = 0;
                            self.top48_wanted = true;
                        } else if in_wall {
                            self.switch_wall_scope(scope);
                        } else if self.view != View::Settings {
                            self.toggle_picker(scope);
                        }
                    }
                }
                if pressed(egui::Key::Num4) {
                    if in_list {
                        self.list_watch_tab = true;
                        self.list_sel = 0;
                    } else if in_wall {
                        self.switch_wall_watch();
                    } else if self.view != View::Settings {
                        self.toggle_watch_picker();
                    }
                }
                // F keys follow tab position (2.10.51,
                // Grid Ripple is tab 2): F1 Wall, F2 Grid
                // Ripple, F3 List, F4 Single, F5 Settings.
                // This moves List/Single/Settings one key
                // right from 2.10.50 -- stated in the
                // cheatsheet, bottom bar and README so the
                // change is never silent.
                if pressed(egui::Key::F1) {
                    self.switch_view(View::Wall);
                } else if pressed(egui::Key::F2) {
                    self.switch_view(View::Ripple);
                } else if pressed(egui::Key::F3) {
                    self.switch_view(View::List);
                } else if pressed(egui::Key::F4) {
                    self.switch_view(View::Focus);
                } else if pressed(egui::Key::F5) {
                    self.switch_view(View::Settings);
                }
                // F6: no page (Data / Smart Money removed
                // in 2.10.50) -- the key does nothing.
            }
            if short_esc && self.funding_card_open {
                // Esc closes the funding card first
                // (2.10.50), one layer at a time.
                self.funding_card_open = false;
            } else if short_esc && self.focus_zone == Some(FocusZone::Sidebar) {
                self.focus_zone = Some(FocusZone::Main);
            } else if short_esc {
                match esc_action(
                    self.current_panel(),
                    self.focus_zone.is_some(),
                    self.view == View::Wall,
                ) {
                    EscAction::ClosePicker => {
                        self.picker_open = None;
                        self.picker_query.clear();
                    }
                    EscAction::BlurFocus => self.focus_zone = None,
                    EscAction::BackToWall => self.switch_view(View::Wall),
                    EscAction::None => {}
                }
            }
            if !consumed && !sidebar_focus {
                // Default arrows (2.9.2, no focus zone needed):
                // Wall select cell + Enter Single; Single coin /
                // shown tier; List row + Enter Single.
                let (up, down, left, right, enter) = (
                    pressed(egui::Key::ArrowUp),
                    pressed(egui::Key::ArrowDown),
                    pressed(egui::Key::ArrowLeft),
                    pressed(egui::Key::ArrowRight),
                    pressed(egui::Key::Enter),
                );
                match self.view {
                    View::Wall => {
                        // PgUp/PgDn page the Wall 24 cells at
                        // a time through the whole pool
                        // (2.10.40), clamped at both ends;
                        // browsing only, selection stays.
                        if pressed(egui::Key::PageDown) {
                            let next = wall_page_step(
                                self.grid_page, self.markets.len(), 1);
                            self.wall_set_page(next);
                        } else if pressed(egui::Key::PageUp) {
                            let next = wall_page_step(
                                self.grid_page, self.markets.len(), -1);
                            self.wall_set_page(next);
                        }
                        let pool = self.markets.len();
                        let (dx, dy) = if right { (1, 0) }
                            else if left { (-1, 0) }
                            else if down { (0, 1) }
                            else if up { (0, -1) }
                            else { (0, 0) };
                        if dx != 0 || dy != 0 {
                            self.wall_cursor = move_wall_cursor(
                                self.wall_cursor, pool, self.wall_cols.max(1), dx, dy);
                            // Header follows the cursor (2.9.16).
                            if self.wall_cursor < self.markets.len() {
                                self.focus_idx = self.wall_cursor;
                                self.pinned_focus_coin = None;
                            }
                            let mode = self.effective_grid();
                            self.grid_page = self.wall_cursor / mode.cells().max(1);
                            self.page_started = Instant::now();
                        } else if enter && self.wall_cursor < self.markets.len() {
                            self.pinned_focus_coin = None;
                            self.focus_idx = self.wall_cursor;
                            self.switch_view(View::Focus);
                            self.chart_view.offset = 0; // keep user candle count (2.9.3)
                        }
                    }
                    View::Ripple => {
                        if pressed(egui::Key::PageDown) {
                            let next = wall_page_step(
                                self.ripple_page, self.ripple_rows.len(), 1);
                            self.ripple_page = next;
                        } else if pressed(egui::Key::PageUp) {
                            let next = wall_page_step(
                                self.ripple_page, self.ripple_rows.len(), -1);
                            self.ripple_page = next;
                        }
                        let (dx, dy) = if right { (1, 0) }
                            else if left { (-1, 0) }
                            else if down { (0, 1) }
                            else if up { (0, -1) }
                            else { (0, 0) };
                        if dx != 0 || dy != 0 || enter {
                            self.ripple_key_move(dx, dy, enter);
                        }
                    }
                    View::Focus => {
                        if left || right {
                            let n = self.markets.len().max(1);
                            let dir = if right { 1i32 } else { -1 };
                            self.focus_idx = (self.focus_idx as i32 + dir)
                                .rem_euclid(n as i32) as usize;
                            self.pinned_focus_coin = None;
                            self.chart_view.offset = 0; // keep user candle count (2.9.3)
                            self.last_switch = Instant::now();
                        } else if up || down {
                            self.chart_view.visible = cycle_points(
                                clamp_points(self.chart_view.visible),
                                if up { 1 } else { -1 },
                            );
                            self.chart_view.offset = 0;
                        }
                    }
                    View::List => {
                        let scope = if self.list_watch_tab {
                            None
                        } else {
                            Some(self.top48_scope)
                        };
                        let (items, _) = self.list_rows(scope, &self.top48_query.clone());
                        if down && self.list_sel + 1 < items.len() {
                            self.list_sel += 1;
                            self.list_scroll_to_sel = true;
                        } else if up && self.list_sel > 0 {
                            self.list_sel -= 1;
                            self.list_scroll_to_sel = true;
                        } else if enter {
                            if let Some(item) = items.get(self.list_sel) {
                                let coin = item.market.coin.clone();
                                let src = item.source;
                                self.handle_row_action(
                                    Some(RowAction::Pick(coin, src)), src);
                            }
                        }
                    }
                    View::Settings => {}
                }
            }
            // Mouse side buttons (2.9.3): Single back/forward
            // switch coin, same order as Left/Right keys.
            if !sidebar_focus && self.view == View::Focus
                && !self.markets.is_empty()
            {
                let (back, fwd) = ctx.input(|i| (
                    i.pointer.button_clicked(egui::PointerButton::Extra1),
                    i.pointer.button_clicked(egui::PointerButton::Extra2),
                ));
                if back || fwd {
                    self.step_focus_full_rank(if fwd { 1 } else { -1 });
                }
            }
            // Points +/- shortcut (2.9.21): same 10-point step
            // as one Wall wheel notch, clamped 60..=180. Wall /
            // List only (points shown there); '+' is Shift+= on
            // the main row or numpad +, '=' alone also counts.
            if !sidebar_focus && !self.mini
                && matches!(self.view, View::Wall | View::Ripple | View::List)
            {
                let dir = if pressed(egui::Key::Plus) || pressed(egui::Key::Equals) {
                    1
                } else if pressed(egui::Key::Minus) {
                    -1
                } else { 0 };
                if dir != 0 {
                    let pts = points_key_step(self.settings.points, dir);
                    self.wheel_set_points(pts);
                }
            }
            // Hold Space to toggle mini/full (2.9.23): hold
            // 400ms, progress fills the toggle row; a tap does
            // nothing. M is the instant letter backup
            // (function-first, handled above). No ? panel (2.9.2).
            let space_down = ctx.input(|i| i.key_down(egui::Key::Space));
            if !sidebar_focus && space_down {
                if self.hold_toggle_source == 0 {
                    self.hold_toggle_at = Some(Instant::now());
                    self.hold_toggle_source = 1;
                    self.hold_toggle_fired = false;
                }
                if self.hold_toggle_source == 1 {
                    ctx.request_repaint();
                    if !self.hold_toggle_fired
                        && self.hold_toggle_progress() >= 1.0
                    {
                        self.hold_toggle_fired = true;
                        self.pending_letter = None;
                        self.toggle_mini(ctx);
                    }
                }
            } else if self.hold_toggle_source == 1 {
                self.hold_toggle_at = None;
                self.hold_toggle_source = 0;
                self.hold_toggle_fired = false;
            }
        }
    }

}
