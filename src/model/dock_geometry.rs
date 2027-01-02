//! Dock/window geometry and monitor placement (split from model.rs in 2.10.42; behaviour unchanged).

use super::*;

/// Main-window minimum size (2.8.1): below this the sidebar +
/// header + wall/list columns overlap, so the window simply
/// refuses to shrink further. Dock mode is exempt (660x462).
pub const MIN_WINDOW_W: f32 = 980.0;
pub const MIN_WINDOW_H: f32 = 640.0;

/// Sidebar bottom cluster (2.10.66): one status row
/// (label + 6px bar) is a fixed-height slot, and the
/// cluster height reserved above it grows by exactly
/// one slot + row spacing while the rate-limit
/// cooldown row is present. The spacer above the
/// cluster absorbs the difference, so Settings /
/// language / theme / version stay pinned to the
/// sidebar bottom and a cooldown appearing or ending
/// never pushes them out of the panel. (Root cause of
/// the old bug: the cooldown row was extra flow height
/// on top of a hard-coded reserve, and the second
/// spacer's max(8.0) could not go negative to absorb
/// it, so the whole cluster overflowed the bottom.)
pub const SIDEBAR_STATUS_ROW_H: f32 = 28.0;
pub const SIDEBAR_ROW_SPACING: f32 = 6.0;
pub fn sidebar_bottom_reserve(cooldown: bool) -> f32 {
    244.0
        + if cooldown {
            SIDEBAR_STATUS_ROW_H + SIDEBAR_ROW_SPACING
        } else {
            0.0
        }
}

/// Clamp a restored window rect into a sane visible range:
/// size MIN_WINDOW_W..=7680 x MIN_WINDOW_H..=4320, position not
/// off-screen left/top beyond a grabbable margin.
/// DB prefetch progress fraction (2.9.4): real done/total, and
/// while anything is still queued it can never read 100% —
/// the old bar showed 100% with 143 items queued because it
/// only measured the visible wall.
pub fn prefetch_frac(done: usize, total: usize, pending: usize) -> f32 {
    if total == 0 {
        return 0.0;
    }
    let frac = (done as f32 / total as f32).clamp(0.0, 1.0);
    if pending > 0 { frac.min(0.99) } else { frac }
}

/// Mini window placement (2.9.23): bottom-left of the CURRENT
/// monitor work area (taskbar excluded), 12pt margin — the same
/// corner as the sidebar Mini/Max toggle, so the toggle reads as
/// one component. `work` is (left, top, right, bottom) in egui
/// points. Supersedes the 2.9.14 primary-monitor top-right rule:
/// mini/max now stay on whichever monitor they were pressed on.
pub fn mini_bottom_left_pos(work: (f32, f32, f32, f32), _w: f32, h: f32) -> (f32, f32) {
    let (left, top, _right, bottom) = work;
    (left + 12.0, (bottom - h - 12.0).max(top))
}

/// Mini placement aligned to the sidebar toggle (2.9.23): the
/// mini window is positioned so its own bottom-left toggle row
/// lands exactly where the sidebar toggle row was on screen
/// (`toggle` = that row's global top-left, `offset` = the mini
/// toggle row's top-left inside the mini window), clamped inside
/// the current monitor work area.
pub fn mini_aligned_pos(
    work: (f32, f32, f32, f32),
    w: f32,
    h: f32,
    toggle: (f32, f32),
    offset: (f32, f32),
) -> (f32, f32) {
    let (left, top, right, bottom) = work;
    (
        (toggle.0 - offset.0).clamp(left, (right - w).max(left)),
        (toggle.1 - offset.1).clamp(top, (bottom - h).max(top)),
    )
}

/// Rightmost monitor work area (2.9.30): Dock always lives at
/// the top-right of the rightmost screen and Dashboard
/// maximizes there, replacing the current-monitor rule.
/// `areas` are (left, top, right, bottom); rightmost = largest
/// right edge, ties broken by the higher top edge.
pub fn rightmost_work_area(areas: &[(f32, f32, f32, f32)]) -> Option<(f32, f32, f32, f32)> {
    areas.iter().copied().max_by(|a, b| {
        a.2.partial_cmp(&b.2).unwrap_or(std::cmp::Ordering::Equal)
            .then(b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal))
    })
}

/// Dock corner margin (2.10.3): 30 PHYSICAL pixels from
/// the right edge and the same 30 from the top (or bottom)
/// edge — the corner sits on a 45-degree diagonal, equal
/// distance both ways, independent of DPI scale. Top and
/// bottom reserve is that same 30px.
pub const DOCK_CORNER_MARGIN_PX: i32 = 30;

/// Dock placement: top-right corner of the work area,
/// 30px equal margins (45-degree corner).
pub fn dock_top_right_pos(work: (f32, f32, f32, f32), w: f32, _h: f32) -> (f32, f32) {
    let (left, top, right, _bottom) = work;
    let m = DOCK_CORNER_MARGIN_PX as f32;
    ((right - w - m).max(left), top + m)
}

/// Exact Dock placement (2.9.34): mixed-DPI monitors made the
/// old points-only maths land off-corner (the work area was
/// divided by the CURRENT window's scale, but the Dock's
/// physical width follows the TARGET monitor's scale, so the
/// right margin shrank/grew by the scale ratio and an edge
/// could be clipped). Compute the landing spot in physical
/// pixels of the target monitor — right edge minus
/// (outer width + 12pt margin) at the target scale, rounded to
/// a whole physical pixel — then convert to the egui points
/// OuterPosition expects by dividing by the current window
/// scale (winit multiplies back by that same scale, so the
/// physical landing is exact whichever monitor the window is
/// coming from; once it lands, current == target and the
/// result is the plain logical corner).
/// `work_phys` is (left, top, right, bottom) physical px,
/// `outer_w` the measured outer width in points (inner DOCK_W
/// plus any invisible frame border).
pub fn dock_top_right_pos_exact(
    work_phys: (f32, f32, f32, f32),
    outer_w: f32,
    target_ppp: f32,
    current_ppp: f32,
) -> (f32, f32) {
    let (left, top, right, _bottom) = work_phys;
    let tp = target_ppp.max(0.5);
    let cp = current_ppp.max(0.5);
    let m = DOCK_CORNER_MARGIN_PX as f32;
    let x_phys = (right - outer_w * tp - m).max(left).round();
    let y_phys = (top + m).round();
    (x_phys / cp, y_phys / cp)
}

/// Dock anchor (2.10.2): right side only on the chosen
/// monitor -- 2 top-right, 5 bottom-right. Pixel
/// reverse-derived from the work area's right edge:
/// x = right - 30px - outer width, y = top + 30px or
/// bottom - 30px - outer height (45-degree equal corner
/// distance, 2.10.3), all in target-monitor physical
/// pixels, rounded whole, clamped inside.
/// Physical-pixel Dock anchor (2.10.2): reverse-derived
/// from the work area right edge, clamped fully inside
/// the work area so the Dock can never land off-screen.
/// Returns whole physical pixels for SetWindowPos.
pub fn dock_anchor_phys(
    work_phys: (f32, f32, f32, f32),
    w_phys: i32,
    h_phys: i32,
    anchor: i64,
    _target_ppp: f32,
) -> (i32, i32) {
    let (left, top, right, bottom) = work_phys;
    // 30 physical px both ways, scale-independent (2.10.3).
    let m = DOCK_CORNER_MARGIN_PX;
    let x = (right as i32 - m - w_phys).clamp(left as i32, (right as i32 - w_phys).max(left as i32));
    let y_raw = if anchor >= 3 { bottom as i32 - m - h_phys } else { top as i32 + m };
    let y = y_raw.clamp(top as i32, (bottom as i32 - h_phys).max(top as i32));
    (x, y)
}

pub fn dock_anchor_pos_exact(
    work_phys: (f32, f32, f32, f32),
    outer_w: f32,
    outer_h: f32,
    anchor: i64,
    target_ppp: f32,
    current_ppp: f32,
) -> (f32, f32) {
    let (left, top, right, bottom) = work_phys;
    let tp = target_ppp.max(0.5);
    let _ = current_ppp;
    let (x_phys, y_phys) = dock_anchor_phys(
        (left, top, right, bottom),
        (outer_w * tp).round() as i32,
        (outer_h * tp).round() as i32,
        anchor,
        tp,
    );
    // Points at the TARGET monitor's scale (2.10.2): the
    // old physical/current-scale conversion overshot off
    // the screen when the scale changed mid-animation --
    // the final OuterPosition got multiplied by the new
    // scale. Target-scale points land exact once the
    // window is on the target monitor, and pin_dock's
    // native SetWindowPos fixes the physical rect anyway.
    (x_phys as f32 / tp, y_phys as f32 / tp)
}

/// Pick the user's Dock monitor (2.9.44) by its stored work
/// rect key "l,t,r,b" (physical px); no key / monitor gone
/// falls back to the rightmost screen (the old default).
pub fn pick_dock_monitor(
    areas: &[(f32, f32, f32, f32)],
    key: &str,
) -> Option<(f32, f32, f32, f32)> {
    if !key.is_empty() {
        let want: Vec<f32> = key.split(',').filter_map(|v| v.parse().ok()).collect();
        if want.len() == 4 {
            if let Some(a) = areas.iter().find(|a| {
                (a.0 - want[0]).abs() < 1.0
                    && (a.1 - want[1]).abs() < 1.0
                    && (a.2 - want[2]).abs() < 1.0
                    && (a.3 - want[3]).abs() < 1.0
            }) {
                return Some(*a);
            }
        }
    }
    rightmost_work_area(areas)
}

/// Maximize decision (2.10.65): maximizing stays on the
/// monitor the window is already on. The decision is a
/// single in-place command -- it carries no target monitor,
/// no position and no size, so no caller can move the
/// window to another screen first (the old Dock-monitor
/// move-then-maximize made title-bar double-click fly to
/// the Dock screen).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MaximizeAction {
    /// Send Maximized(true) only; OS maximizes in place.
    MaximizeInPlace,
    /// Send Maximized(false) only; restore in place.
    RestoreInPlace,
}
pub fn maximize_action(currently_maximized: bool) -> MaximizeAction {
    if currently_maximized {
        MaximizeAction::RestoreInPlace
    } else {
        MaximizeAction::MaximizeInPlace
    }
}

/// Point at arc-length `d` along a rounded rect's border
/// (2.9.38), clockwise from the top edge's left end of the
/// straight run. The Checking light dot used to travel the
/// sharp square perimeter, so it cut across outside the
/// rounded corner and snapped direction at each corner --
/// visibly not smooth. This walks the real border: straight
/// runs joined by quarter-circle arcs of radius `r`, constant


#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::*;

#[test]
    fn sidebar_cooldown_reserve_grows_by_one_status_row() {
        // The spacer shrinks by exactly the cooldown
        // row's height, so the pinned bottom cluster
        // (Settings/language/theme/version) never moves.
        assert_eq!(
            sidebar_bottom_reserve(true) - sidebar_bottom_reserve(false),
            SIDEBAR_STATUS_ROW_H + SIDEBAR_ROW_SPACING
        );
    }

#[test]
    fn maximize_stays_on_current_monitor() {
        // 2.10.65: the whole decision is one in-place
        // command; there is no monitor/position/size in
        // the result to move the window with.
        assert_eq!(maximize_action(false), MaximizeAction::MaximizeInPlace);
        assert_eq!(maximize_action(true), MaximizeAction::RestoreInPlace);
    }

#[test]
    fn mini_pool_top48() {
        assert_eq!(MINI_POOL, 48);
        // Dock overall 1.28:1 (2.9.43), full-width 16:9 chart.
        assert!((DOCK_W / DOCK_H - 1.28).abs() < 0.002);
        // Checking dot rides the rounded border smoothly
        // (2.9.38): consecutive arc-length steps never jump,
        // and corner points sit on the radius-8 arc (inside
        // the sharp corner, not cutting across outside it).
        let (bw, bh, br) = (172.0f32, 30.0f32, 8.0f32);
        let per = rounded_rect_perimeter(bw, bh, br);
        assert!((per - (2.0 * (156.0 + 14.0) + 2.0 * std::f32::consts::PI * 8.0)).abs() < 0.01);
        let mut prev = rounded_rect_border_point(bw, bh, br, 0.0);
        assert_eq!(prev, (8.0, 0.0));
        for i in 1..=400 {
            let d = per * i as f32 / 400.0;
            let pt = rounded_rect_border_point(bw, bh, br, d);
            let step = ((pt.0 - prev.0).powi(2) + (pt.1 - prev.1).powi(2)).sqrt();
            assert!(step <= per / 400.0 + 0.01, "jump at {d}: {step}");
            assert!(pt.0 >= -0.01 && pt.0 <= bw + 0.01);
            assert!(pt.1 >= -0.01 && pt.1 <= bh + 0.01);
            prev = pt;
        }
        // Mid top-right arc: on the circle, inside the corner.
        let mid_arc = rounded_rect_border_point(bw, bh, br, 156.0 + std::f32::consts::FRAC_PI_4 * 8.0);
        let dist_c = ((mid_arc.0 - 164.0).powi(2) + (mid_arc.1 - 8.0).powi(2)).sqrt();
        assert!((dist_c - 8.0).abs() < 0.01, "{mid_arc:?}");
        assert!(mid_arc.0 < bw && mid_arc.1 > 0.0);
        // Auto carousel wraps inside Top 48.
        assert_eq!(mini_next_idx(Some(47), 48, 1, true), Some(0));
        assert_eq!(mini_next_idx(Some(0), 48, -1, true), Some(47));
        // Wheel stops at both ends.
        assert_eq!(mini_next_idx(Some(47), 48, 1, false), Some(47));
        assert_eq!(mini_next_idx(Some(0), 48, -1, false), Some(0));
        // Coin outside pool enters at #1 (2.10.28 fix).
        assert_eq!(mini_next_idx(None, 48, 1, true), Some(0));
        // 2.10.28: outside-pool coin enters at head,
        // never teleports to last on one notch.
        assert_eq!(mini_next_idx(None, 48, -1, false), Some(0));
        assert_eq!(mini_next_idx(Some(3), 0, 1, true), None);
    }

    #[test]
    fn dock_window_second_slot() {
        // Showing coin always in slot two: -1, showing, +1..+3.
        assert_eq!(dock_window_indices(2, 48), vec![1, 2, 3, 4, 5]);
        assert_eq!(dock_window_indices(10, 48), vec![9, 10, 11, 12, 13]);
        // Wraps inside Top 48 at both ends.
        assert_eq!(dock_window_indices(0, 48), vec![47, 0, 1, 2, 3]);
        assert_eq!(dock_window_indices(47, 48), vec![46, 47, 0, 1, 2]);
        assert_eq!(dock_window_indices(1, 48), vec![0, 1, 2, 3, 4]);
        // Short / empty pools.
        assert_eq!(dock_window_indices(0, 3), vec![0, 1, 2]);
        assert!(dock_window_indices(0, 0).is_empty());
    }

    #[test]
    fn rightmost_monitor_and_dock_corner() {
        let areas = [
            (0.0, 0.0, 1920.0, 1040.0),
            (1920.0, 0.0, 3840.0, 1040.0),
            (-1280.0, 0.0, 0.0, 984.0),
        ];
        assert_eq!(rightmost_work_area(&areas), Some((1920.0, 0.0, 3840.0, 1040.0)));
        assert_eq!(rightmost_work_area(&[]), None);
        // Dock top-right, 30px equal margins (45-degree corner).
        assert_eq!(dock_top_right_pos((1920.0, 0.0, 3840.0, 1040.0), 380.0, 268.0), (3430.0, 30.0));
        // Exact placement (2.9.34), same scale: plain corner.
        assert_eq!(
            dock_top_right_pos_exact((1920.0, 0.0, 3840.0, 1040.0), 380.0, 1.0, 1.0),
            (3430.0, 30.0)
        );
        // Mixed DPI: target 150%, window coming from 100%.
        // Physical x = 3840 - 380*1.5 - 30 = 3240, sent as points
        // at the current 100% scale; margins stay 30 physical
        // px both ways at any scale, nothing clipped.
        assert_eq!(
            dock_top_right_pos_exact((1920.0, 0.0, 3840.0, 1560.0), 380.0, 1.5, 1.0),
            (3240.0, 30.0)
        );
        // Once landed (current == target) it is the logical
        // corner of the 1280pt-wide work area.
        assert_eq!(
            dock_top_right_pos_exact((1920.0, 0.0, 3840.0, 1560.0), 380.0, 1.5, 1.5),
            (2160.0, 20.0)
        );
        // Invisible frame border counts in the outer width.
        assert_eq!(
            dock_top_right_pos_exact((0.0, 0.0, 1920.0, 1040.0), 396.0, 1.0, 1.0),
            (1494.0, 30.0)
        );
    }

    #[test]
    fn mini_bottom_left_aligned_and_anim() {
        // Current monitor 1920x1080, taskbar 40px: work bottom 1040.
        let work = (0.0, 0.0, 1920.0, 1040.0);
        assert_eq!(mini_bottom_left_pos(work, 380.0, 240.0), (12.0, 788.0));
        // Secondary monitor to the right: its own work area origin.
        let work2 = (1920.0, 0.0, 4480.0, 1400.0);
        assert_eq!(mini_bottom_left_pos(work2, 380.0, 240.0), (1932.0, 1148.0));
        // Toggle-aligned: sidebar toggle row global (10, 852),
        // mini toggle offset (10, 196) -> mini top-left (0, 656),
        // so the mini toggle row lands on the sidebar row.
        assert_eq!(
            mini_aligned_pos(work, 380.0, 240.0, (10.0, 852.0), (10.0, 196.0)),
            (0.0, 656.0)
        );
        // Clamped inside the work area, never off-screen.
        assert_eq!(
            mini_aligned_pos(work, 380.0, 240.0, (-50.0, 2000.0), (10.0, 196.0)),
            (0.0, 800.0)
        );
        // Animation easing + rect lerp endpoints and midpoint.
        assert_eq!(ease_out_cubic(0.0), 0.0);
        assert_eq!(ease_out_cubic(1.0), 1.0);
        assert!(ease_out_cubic(0.5) > 0.5);
        assert_eq!(smoothstep(0.0), 0.0);
        assert_eq!(smoothstep(1.0), 1.0);
        assert!((smoothstep(0.5) - 0.5).abs() < 1e-6);
        let from = (0.0, 0.0, 1920.0, 1040.0);
        let to = (0.0, 656.0, 380.0, 240.0);
        assert_eq!(lerp_rect(from, to, 0.0), from);
        assert_eq!(lerp_rect(from, to, 1.0), to);
        let mid = lerp_rect(from, to, 0.5);
        assert!(mid.2 < 1000.0 && mid.1 > 400.0);
    }

    #[test]
    fn window_clamp_visible() {
        assert_eq!(
            clamp_window(-5000.0, -100.0, 100.0, 50.0),
            (-200.0, 0.0, MIN_WINDOW_W, MIN_WINDOW_H)
        );
        assert_eq!(clamp_window(100.0, 80.0, 1440.0, 900.0), (100.0, 80.0, 1440.0, 900.0));
    }

    #[test]
    fn list_columns_drop_secondary_when_narrow() {
        // Full width: everything shows.
        assert_eq!(
            list_columns(1100.0),
            ListColumns { sparkline: true, volume: true, funding: true, source: true }
        );
        // Min-window list width (~744px): source+funding drop.
        assert_eq!(
            list_columns(744.0),
            ListColumns { sparkline: true, volume: true, funding: false, source: false }
        );
        // Picker dropdown width (~620px): only the sparkline stays.
        assert_eq!(
            list_columns(620.0),
            ListColumns { sparkline: true, volume: false, funding: false, source: false }
        );
    }

    #[test]
    fn dock_anchor_right_side_and_monitor_pick() {
        let work = (1920.0, 0.0, 3840.0, 1040.0);
        // 660x515 dock, 30px margins, ppp 1: right edge
        // 3840-30-660=3150; bottom 1040-30-515=495.
        assert_eq!(dock_anchor_pos_exact(work, 660.0, 515.0, 2, 1.0, 1.0), (3150.0, 30.0));
        assert_eq!(dock_anchor_pos_exact(work, 660.0, 515.0, 5, 1.0, 1.0), (3150.0, 495.0));
        // Legacy left/centre values land right too.
        assert_eq!(dock_anchor_pos_exact(work, 660.0, 515.0, 0, 1.0, 1.0), (3150.0, 30.0));
        assert_eq!(dock_anchor_pos_exact(work, 660.0, 515.0, 3, 1.0, 1.0), (3150.0, 495.0));
        // Mixed DPI: target 1.5x. Physical x=3840-990-30
        // =2820, y=30; target-scale points 1880/20.
        assert_eq!(dock_anchor_pos_exact(work, 660.0, 515.0, 2, 1.5, 1.0), (1880.0, 20.0));
        // Bottom-right physical y=1040-773-30=237 (515*1.5
        // rounds 773); points 237/1.5=158.
        assert_eq!(dock_anchor_pos_exact(work, 660.0, 515.0, 5, 1.5, 1.0), (1880.0, 158.0));
        // Physical clamp: oversized dock pins to work left/top.
        assert_eq!(dock_anchor_phys((0.0, 0.0, 800.0, 600.0), 990, 773, 5, 1.5), (0, 0));
        let areas = vec![(0.0, 0.0, 1920.0, 1040.0), work];
        assert_eq!(pick_dock_monitor(&areas, "0,0,1920,1040"), Some(areas[0]));
        assert_eq!(pick_dock_monitor(&areas, ""), Some(work));
        assert_eq!(pick_dock_monitor(&areas, "9,9,9,9"), Some(work));
    }

}
