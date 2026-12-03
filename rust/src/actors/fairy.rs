//! A flying fairy crossing Ave A.
//!
//! It drifts horizontally with a gentle vertical bob and cycles the three
//! `fairy_baby` wing frames. Crossing the world edge wraps it back to the other
//! side, so it is always visible somewhere on the avenue.

use crate::canvas::{Canvas, CYAN};
use crate::data::Data;
use crate::frame::FrameContext;
use crate::world::{SCREEN_H, WORLD_W};

pub const ACTOR_ROW: i32 = 55;
const SPEED: f32 = 9.0;
const SCARED_SPEED: f32 = 32.0;
const SCARED_SECONDS: f32 = 2.0;
const FLAP_SECONDS: f32 = 0.12;
const BOB_SPEED: f32 = 2.1;
const BOB_HEIGHT: f32 = 2.0;
const MARGIN: f32 = 14.0;
const FLAP_SEQUENCE: [&str; 4] = ["primary", "a", "b", "a"];

pub struct Fairy {
    pub x: f32,
    pub dir: i32,
    /// Flap accumulator.
    pub timer: f32,
    pub frame: usize,
    /// Seconds left in the "scared by a pebble" flee state.
    pub scared: f32,
    bob_phase: f32,
}

impl Fairy {
    pub fn new(start_x: f32) -> Self {
        Fairy {
            x: start_x.clamp(-MARGIN, WORLD_W as f32 + MARGIN),
            dir: -1,
            timer: 0.0,
            frame: 0,
            scared: 0.0,
            bob_phase: 1.3,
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
        if self.x < -MARGIN {
            self.x = WORLD_W as f32 + MARGIN;
        } else if self.x > WORLD_W as f32 + MARGIN {
            self.x = -MARGIN;
        }

        self.bob_phase += dt * BOB_SPEED;
        self.timer += dt;
        while self.timer >= FLAP_SECONDS {
            self.timer -= FLAP_SECONDS;
            self.frame = (self.frame + 1) % FLAP_SEQUENCE.len();
        }
    }

    pub fn bob(&self) -> f32 {
        (self.bob_phase.sin() * BOB_HEIGHT).round()
    }

    /// Flee from a pebble that landed nearby. The fairy leaves in the opposite
    /// direction for a short burst, matching `WALKING_FAIRY_SCARED_SPEED`.
    pub fn startle_from(&mut self, world_x: f32, row: i32) {
        if (ACTOR_ROW - row).abs() > 10 || (world_x - self.x).abs() > 14.0 {
            return;
        }
        self.scared = SCARED_SECONDS;
        self.dir = if world_x >= self.x { -1 } else { 1 };
    }

    pub fn draw(&self, canvas: &mut Canvas, data: &Data, player_row: i32, ctx: &FrameContext) {
        if (ACTOR_ROW - player_row).abs() > 10 {
            return;
        }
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
        let feet = SCREEN_H - 7 - 7 + self.bob() as i32;
        let x = self.x.round() as i32 - ctx.camera_x - width / 2;
        canvas.sprite(
            x,
            feet - art.len() as i32 + 1,
            art,
            mask,
            &data.colors,
            CYAN,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fairy_wraps_and_stays_in_the_extended_world_bounds() {
        let mut f = Fairy::new(64.0);
        for _ in 0..4_000 {
            f.update(0.05);
            assert!(f.x >= -MARGIN - 0.01);
            assert!(f.x <= WORLD_W as f32 + MARGIN + 0.01);
            assert!(f.bob().abs() <= BOB_HEIGHT.ceil());
        }
    }

    #[test]
    fn a_pebble_landing_nearby_scares_the_fairy_away() {
        let mut f = Fairy::new(100.0);
        f.startle_from(101.0, ACTOR_ROW);
        assert!(f.scared > 0.0);
        assert_eq!(f.dir, -1, "flees left when the pebble lands to its right");
        f.update(0.05);
        assert!(f.x < 100.0);
    }

    #[test]
    fn fairy_flap_advances_on_its_own_clock() {
        let mut f = Fairy::new(20.0);
        let first = f.frame;
        for _ in 0..3 {
            f.update(FLAP_SECONDS);
        }
        assert_ne!(f.frame, first);
    }
}
