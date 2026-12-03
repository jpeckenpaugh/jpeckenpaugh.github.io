//! Shared per-frame scene state.
//!
//! Every scene machine reads depth, sky size, ground line, and camera from this
//! one struct. `draw_street` builds it once from the player and `StreetView`,
//! so machines never reach back into `world` state themselves.

use std::cell::Cell;
use std::time::Instant;

use crate::depth;
use crate::world::{Player, StreetView, SCREEN_H, SCREEN_W, WORLD_W};

/// Foreground line every prop stands on (houses, trees, flowers, actors).
pub const GROUND_BASE: i32 = SCREEN_H - 4;
/// World-x centre of the avenue's road. The road is projected from this, not
/// from the viewport, so strafing carries it across the screen.
pub const ROAD_CENTER_WORLD: i32 = (WORLD_W - 1) / 2;

pub struct FrameContext {
    /// Depth stop, 5..200.
    pub row: i32,
    /// Rows of sky visible at this depth, 5..25.
    pub sky_rows: i32,
    /// Screen row where the ground begins (the sky window's bottom).
    pub horizon: i32,
    /// Screen row the foreground props stand on.
    pub ground_base: i32,
    /// World centre of the road and its projected screen position.
    pub road_center_world: i32,
    pub road_center_screen: i32,
    pub camera_x: i32,
    /// Seconds since the scene clock started. Reserved for animated machines.
    pub time: f32,
    /// Capture/debug mode: pin the scene clock so two builds can be compared.
    pub frozen: bool,
}

thread_local! {
    static CLOCK_START: Cell<Option<Instant>> = const { Cell::new(None) };
}

fn now_seconds() -> f32 {
    CLOCK_START.with(|slot| {
        let start = slot.get().unwrap_or_else(|| {
            let now = Instant::now();
            slot.set(Some(now));
            now
        });
        start.elapsed().as_secs_f32()
    })
}

impl FrameContext {
    pub fn new(player: &Player, view: &StreetView) -> Self {
        let row = player.row.clamp(depth::STEP, depth::TOTAL);
        let sky_rows = depth::sky_rows(row);
        // The ground begins where the sky window ends, as in `cottage_v04`'s
        // `build_scene_zones`: at depth the sky shrinks to 5 rows and the
        // street fills the rest instead of leaving a dark band.
        let horizon = depth::sky_rows(row).clamp(1, SCREEN_H - 1);
        let camera_x = view.camera_x.clamp(0, WORLD_W - SCREEN_W);
        let frozen = matches!(
            std::env::var("LOKARTA_FREEZE")
                .unwrap_or_default()
                .trim()
                .to_ascii_lowercase()
                .as_str(),
            "1" | "true" | "yes" | "on"
        );
        FrameContext {
            row,
            sky_rows,
            horizon,
            ground_base: GROUND_BASE,
            road_center_world: ROAD_CENTER_WORLD,
            road_center_screen: ROAD_CENTER_WORLD - camera_x,
            camera_x,
            time: if frozen { 0.0 } else { now_seconds() },
            frozen,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::StreetView;

    fn view() -> StreetView<'static> {
        StreetView {
            camera_x: 0,
            facing: "front",
            step: 0,
            blink: false,
            prompt: None,
        }
    }

    #[test]
    fn frame_tracks_depth_and_sky_window() {
        let mut player = Player::default();
        player.row = 55;
        let ctx = FrameContext::new(&player, &view());
        assert_eq!(ctx.row, 55);
        assert_eq!(ctx.sky_rows, depth::sky_rows(55));
        assert_eq!(ctx.horizon, depth::sky_rows(55));
        assert!(ctx.horizon > 0 && ctx.horizon < SCREEN_H);
        assert_eq!(ctx.ground_base, GROUND_BASE);
        assert_eq!(ctx.road_center_screen, ROAD_CENTER_WORLD - ctx.camera_x);
        assert!(ctx.time >= 0.0);
    }

    #[test]
    fn frame_clamps_camera_to_world() {
        let mut player = Player::default();
        player.row = 15;
        let mut v = view();
        v.camera_x = WORLD_W + 500;
        let ctx = FrameContext::new(&player, &v);
        assert_eq!(ctx.camera_x, WORLD_W - SCREEN_W);
    }
}
