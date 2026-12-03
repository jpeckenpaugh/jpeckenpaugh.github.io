//! A real pebble throw.
//!
//! `travel_v01` lets the player throw a collected pebble in an arc: `t`
//! consumes one pebble, the projectile flies toward the facing direction, and
//! nearby actors react. This module provides the same playable mechanic so the
//! `Pebbles / Throw / Time` HUD reads real state rather than a painted-on fake.
//!
//! State lives in a thread-local like the ambient actors, so `scene` can draw
//! projectiles without widening `StreetView` or owning a second mutable world.

use std::cell::RefCell;

use crate::actors;
use crate::canvas::Canvas;
use crate::frame::FrameContext;
use crate::world::SCREEN_H;

/// Matches `THROW_COOLDOWN_SECONDS` in `travel_v01`.
pub const COOLDOWN_SECONDS: f32 = 1.0;
const FLIGHT_SECONDS: f32 = 0.55;
const RANGE: f32 = 30.0;
const ARC_HEIGHT: f32 = 6.0;
const PEBBLE_COLOR: (u8, u8, u8) = (235, 220, 170);
const SHOT_CHAR: char = '*';

#[derive(Clone, Copy)]
struct Shot {
    start_x: f32,
    target_x: f32,
    row: i32,
    elapsed: f32,
    landed: bool,
}

struct Thrower {
    shots: Vec<Shot>,
    cooldown: f32,
    last_time: f32,
    started: bool,
}

thread_local! {
    static THROWER: RefCell<Thrower> = RefCell::new(Thrower {
        shots: Vec::new(),
        cooldown: 0.0,
        last_time: 0.0,
        started: false,
    });
}

/// Try to throw one pebble. Returns false while cooling down; the caller owns
/// the pebble count and should decrement only on `true`.
pub fn try_throw(player_x: i32, facing: &str, row: i32) -> bool {
    THROWER.with(|cell| {
        let mut t = cell.borrow_mut();
        if t.cooldown > 0.0 {
            return false;
        }
        let dir = if facing == "left" { -1.0 } else { 1.0 };
        let start_x = player_x as f32 + dir * 3.0;
        t.shots.push(Shot {
            start_x,
            target_x: start_x + dir * RANGE,
            row,
            elapsed: 0.0,
            landed: false,
        });
        t.cooldown = COOLDOWN_SECONDS;
        true
    })
}

/// Remaining cooldown for the HUD.
pub fn cooldown() -> f32 {
    THROWER.with(|cell| cell.borrow().cooldown.max(0.0))
}

/// Advance and draw projectiles. Called once per scene frame after the ambient
/// actors, so an impact can startle them without borrowing their state twice.
pub fn draw(canvas: &mut Canvas, ctx: &FrameContext) {
    THROWER.with(|cell| {
        let mut t = cell.borrow_mut();
        let dt = if t.started {
            (ctx.time - t.last_time).clamp(0.0, 0.1)
        } else {
            t.started = true;
            0.0
        };
        t.last_time = ctx.time;
        t.cooldown = (t.cooldown - dt).max(0.0);

        let feet = SCREEN_H - 7;
        for shot in &mut t.shots {
            if shot.landed {
                continue;
            }
            shot.elapsed += dt;
            let progress = (shot.elapsed / FLIGHT_SECONDS).clamp(0.0, 1.0);
            let x = shot.start_x + (shot.target_x - shot.start_x) * progress;
            let lift = ARC_HEIGHT * (std::f32::consts::PI * progress).sin();
            let y = feet as f32 - 5.0 - lift;
            canvas.put(
                x.round() as i32 - ctx.camera_x,
                y.round() as i32,
                SHOT_CHAR,
                PEBBLE_COLOR,
            );
            if progress >= 1.0 {
                shot.landed = true;
                actors::startle_at(shot.target_x, shot.row);
            }
        }
        // Keep only shots that have not been fully consumed.
        t.shots.retain(|s| !s.landed);
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn reset() {
        THROWER.with(|cell| {
            let mut t = cell.borrow_mut();
            t.shots.clear();
            t.cooldown = 0.0;
        });
    }

    #[test]
    fn throw_respects_the_cooldown() {
        reset();
        // First throw starts the cooldown, the second is refused.
        assert!(try_throw(50, "right", 55));
        assert!(!try_throw(50, "right", 55));
        reset();
    }

    #[test]
    fn a_shot_targets_the_facing_direction() {
        reset();
        assert!(try_throw(50, "left", 55));
        let shot = THROWER.with(|cell| cell.borrow().shots[0]);
        assert!(shot.target_x < shot.start_x);
        assert!(shot.start_x < 50.0);
        reset();
    }
}
