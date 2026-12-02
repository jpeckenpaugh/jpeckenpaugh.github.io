//! Shared per-frame scene state.
//!
//! Every scene machine reads depth, sky size, ground line, and camera from this
//! one struct. `draw_street` builds it once from the player and `StreetView`,
//! so machines never reach back into `world` state themselves.

use std::cell::Cell;
use std::time::Instant;

use crate::depth;
use crate::world::{Player, StreetView, SCREEN_H, SCREEN_W, WORLD_W};

pub struct FrameContext {
    /// Depth stop, 5..200.
    pub row: i32,
    /// Rows of sky visible at this depth, 5..25.
    pub sky_rows: i32,
    /// Screen row where the ground begins.
    pub horizon: i32,
    pub camera_x: i32,
    /// Seconds since the scene clock started. Reserved for animated machines.
    pub time: f32,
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
        // The ground line keeps the old street's house/tree anchoring
        // (`horizon + 6`), while the sky field clips independently to
        // `sky_rows`. This preserves the facade layout as depth changes.
        let horizon = (depth::horizon(row) + 6).clamp(1, SCREEN_H - 1);
        let camera_x = view.camera_x.clamp(0, WORLD_W - SCREEN_W);
        FrameContext {
            row,
            sky_rows,
            horizon,
            camera_x,
            time: now_seconds(),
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
        assert_eq!(ctx.horizon, depth::horizon(55) + 6);
        assert!(ctx.horizon > 0 && ctx.horizon < SCREEN_H);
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
