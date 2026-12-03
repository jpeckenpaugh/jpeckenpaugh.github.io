//! Depth math, mirrored from `cottage_v04.py`.
//!
//! These helpers mirror the Python API for parity and tests, even where the
//! slice only needs a subset of them at runtime.
//!
//! The original world is not a flat side-scroller: it has 200 ground rows
//! travelled in 5-row stops. Walking "up" moves toward the horizon; the visible
//! ground window and the address label depend on that row, not on x.

pub const STEP: i32 = 5;
/// Travel moves one landscape row per press, as in travel_v01.
pub const TRAVEL_STEP: i32 = 1;
pub const TOTAL: i32 = 200;
pub const SKY_MIN: i32 = 5;
pub const SKY_MAX: i32 = 25;
#[allow(dead_code)]
pub const VISIBLE_GROUND: i32 = 25;

/// Total ground visible from the horizon, clamped like the Python helper.
pub fn visible_total(position: i32) -> i32 {
    position.clamp(STEP, TOTAL)
}

pub fn sky_rows(position: i32) -> i32 {
    (SKY_MAX - (visible_total(position) - STEP)).clamp(SKY_MIN, SKY_MAX)
}

pub fn visible_ground_rows(position: i32) -> i32 {
    VISIBLE_GROUND.min(visible_total(position))
}

pub fn hidden_ground_rows(position: i32) -> i32 {
    (visible_total(position) - visible_ground_rows(position)).max(0)
}

#[allow(dead_code)]
pub fn window_start(position: i32) -> i32 {
    (visible_total(position) - visible_ground_rows(position)).max(0)
}

/// Project a world depth into the visible screen band.
///
/// Mirrors `horizon_depth_state` in `cottage_v04.py`: depths at or beyond the
/// hidden rows are foreground; nearer depths are backside and compress toward
/// the horizon at half rate. Backside sprites are drawn before the ground so
/// it can occlude them.
pub fn horizon_depth_state(
    depth_index: i32,
    hidden_ground_rows: i32,
    ground_top_y: i32,
) -> (bool, i32) {
    let depth = depth_index.max(0);
    let hidden = hidden_ground_rows.max(0);
    if hidden <= depth {
        (false, ground_top_y + (depth - hidden))
    } else {
        (true, ground_top_y + ((hidden - depth) / 2))
    }
}

/// A stable mapping from depth to the street's horizon row (0..30 screen).
/// Low rows are close (sky-heavy); high rows are far (ground-heavy). Kept for
/// parity with `cottage_v04`; `FrameContext` now uses the sky window directly.
#[allow(dead_code)]
pub fn horizon(position: i32) -> i32 {
    let sky = sky_rows(position); // 5..25
    6 + (sky - SKY_MIN) * 8 / (SKY_MAX - SKY_MIN)
}

/// The original street's address bands are depth bands, not x bands.
pub fn address(position: i32) -> String {
    if position >= 90 {
        "Ave C".into()
    } else if position >= 60 {
        "Ave B".into()
    } else if position >= 50 {
        "#1 Ave A".into()
    } else {
        "Main Street".into()
    }
}

/// Next/previous 5-row stop with wrap-around, matching travel_v01's bounce.
pub fn step_up(position: i32) -> i32 {
    if position - TRAVEL_STEP < STEP {
        TOTAL
    } else {
        position - TRAVEL_STEP
    }
}

pub fn step_down(position: i32) -> i32 {
    if position + TRAVEL_STEP > TOTAL {
        STEP
    } else {
        position + TRAVEL_STEP
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sky_matches_cottage_v04() {
        assert_eq!(sky_rows(5), 25);
        assert_eq!(sky_rows(15), 15);
        assert_eq!(sky_rows(25), 5);
        assert_eq!(sky_rows(55), 5);
        assert_eq!(sky_rows(200), 5);
    }

    #[test]
    fn ground_window_matches_cottage_v04() {
        assert_eq!(window_start(5), 0);
        assert_eq!(window_start(15), 0);
        assert_eq!(window_start(25), 0);
        assert_eq!(window_start(55), 30);
        assert_eq!(window_start(200), 175);
    }

    #[test]
    fn hidden_rows_and_horizon_projection() {
        assert_eq!(hidden_ground_rows(15), 0);
        assert_eq!(hidden_ground_rows(35), 10);
        assert_eq!(horizon_depth_state(0, 0, 15), (false, 15));
        assert_eq!(horizon_depth_state(0, 10, 5), (true, 10));
        assert_eq!(horizon_depth_state(8, 10, 5), (true, 6));
        assert_eq!(horizon_depth_state(10, 10, 5), (false, 5));
        assert_eq!(horizon_depth_state(20, 10, 5), (false, 15));
    }

    #[test]
    fn address_is_depth_based() {
        assert_eq!(address(15), "Main Street");
        assert_eq!(address(49), "Main Street");
        assert_eq!(address(50), "#1 Ave A");
        assert_eq!(address(59), "#1 Ave A");
        assert_eq!(address(60), "Ave B");
        assert_eq!(address(89), "Ave B");
        assert_eq!(address(90), "Ave C");
    }

    #[test]
    fn travel_steps_wrap() {
        assert_eq!(step_up(5), 200);
        assert_eq!(step_up(15), 14);
        assert_eq!(step_down(200), 5);
        assert_eq!(step_down(15), 16);
    }

    #[test]
    fn horizon_moves_up_as_you_go_far() {
        assert!(horizon(200) < horizon(15));
        assert!(horizon(5) >= horizon(15));
    }
}
