//! A flying fairy crossing Ave A.
//!
//! Mirrors `travel_v01.update_walking_fairy`: it crosses the avenue at house
//! #12's depth, wraps at the world edge, and cycles the five-frame wing flap.
//! There is no vertical bob in the Python reference.

use crate::canvas::{Canvas, CYAN};
use crate::data::Data;
use crate::depth;
use crate::frame::FrameContext;
use crate::world::{SCREEN_H, SCREEN_W, WORLD_W};

use super::ambient_colors;

pub const ACTOR_ROW: i32 = 31;
const SPEED: f32 = 8.0;
const SCARED_SPEED: f32 = 32.0;
const SCARED_SECONDS: f32 = 2.0;
const FLAP_SECONDS: f32 = 0.12;
const STARTLE_RADIUS: f32 = 30.0;
const WIDTH: f32 = 9.0;
const FLAP_SEQUENCE: [&str; 5] = ["primary", "a", "b", "a", "primary"];

pub struct Fairy {
    /// World-space left edge.
    pub x: f32,
    pub world_row: i32,
    pub dir: i32,
    /// Flap accumulator.
    pub timer: f32,
    pub frame: usize,
    /// Seconds left in the "scared by a pebble" flee state.
    pub scared: f32,
}

impl Fairy {
    pub fn new(start_x: f32) -> Self {
        Fairy {
            x: start_x,
            world_row: ACTOR_ROW,
            dir: -1,
            timer: 0.0,
            frame: 0,
            scared: 0.0,
        }
    }

    pub fn update(&mut self, dt: f32) {
        let dt = dt.clamp(0.0, 0.1);
        self.scared = (self.scared - dt).max(0.0);
        let speed = if self.scared > 0.0 {
            SCARED_SPEED
        } else {
            SPEED
        };
        self.x += self.dir as f32 * speed * dt;
        if self.dir < 0 && self.x + WIDTH - 1.0 < 0.0 {
            self.x = WORLD_W as f32 - 1.0;
            self.scared = 0.0;
            self.dir = -1;
        } else if self.dir > 0 && self.x > WORLD_W as f32 {
            self.x = -(WIDTH - 1.0);
            self.scared = 0.0;
            self.dir = -1;
        }

        self.timer += dt;
        while self.timer >= FLAP_SECONDS {
            self.timer -= FLAP_SECONDS;
            self.frame = (self.frame + 1) % FLAP_SEQUENCE.len();
        }
    }

    /// Flee from a pebble that landed nearby. The fairy leaves in the opposite
    /// direction for a short burst, matching `WALKING_FAIRY_SCARED_SPEED`.
    pub fn startle_from(&mut self, world_x: f32, row: i32) {
        if (self.world_row - row).abs() > 10 || (world_x - self.x).abs() > STARTLE_RADIUS {
            return;
        }
        self.scared = SCARED_SECONDS;
        self.dir = if world_x >= self.x { -1 } else { 1 };
    }

    pub fn draw(&self, canvas: &mut Canvas, data: &Data, ctx: &FrameContext) {
        let Some(fairy) = data.opponent("fairy_baby") else {
            return;
        };
        let frame = FLAP_SEQUENCE[self.frame % FLAP_SEQUENCE.len()];
        let (art, mask) = fairy
            .variants
            .get(frame)
            .map(|s| (&s.art, &s.mask))
            .unwrap_or((&fairy.art, &fairy.mask));
        let width = art.iter().map(|r| r.chars().count()).max().unwrap_or(0) as i32;
        let ground_start = depth::window_start(ctx.row);
        let base_y = ctx.horizon + (self.world_row - ground_start);
        let top = base_y - (art.len() as i32 - 1);
        let x = self.x.round() as i32 - ctx.camera_x;
        if x + width <= 0 || x >= SCREEN_W {
            return;
        }
        if top + art.len() as i32 <= ctx.horizon || top > SCREEN_H - 1 {
            return;
        }
        let colors = ambient_colors(data);
        canvas.sprite(x, top, art, mask, &colors, CYAN);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fairy_crosses_left_and_wraps() {
        let mut f = Fairy::new(-(WIDTH - 1.0) + 0.1);
        f.update(0.1);
        assert_eq!(f.world_row, ACTOR_ROW);
        assert!(f.x > WORLD_W as f32 / 2.0);
    }

    #[test]
    fn a_pebble_landing_nearby_scares_the_fairy_away() {
        let mut f = Fairy::new(626.0);
        f.startle_from(627.0, ACTOR_ROW);
        assert!(f.scared > 0.0);
        assert_eq!(f.dir, -1, "flees left when the pebble lands to its right");
        f.update(0.05);
        assert!(f.x < 626.0);
    }

    #[test]
    fn fairy_flap_advances_on_its_own_clock() {
        let mut f = Fairy::new(626.0);
        let first = f.frame;
        for _ in 0..3 {
            f.update(FLAP_SECONDS);
        }
        assert_ne!(f.frame, first);
    }
}
