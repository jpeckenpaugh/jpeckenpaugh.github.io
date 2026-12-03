//! The ambient walking mushroom on Ave A.
//!
//! It crosses the avenue at house #9's depth and wraps at the world edge,
//! matching `travel_v01.update_walking_mushroom`. A nearby pebble can startle
//! it into the frown → blink → burrow → hidden → emerge chain.

use crate::canvas::{Canvas, WHITE};
use crate::data::Data;
use crate::depth;
use crate::frame::FrameContext;
use crate::world::{SCREEN_H, SCREEN_W, WORLD_W};

use super::{ambient_colors, no_blink};

pub const ACTOR_ROW: i32 = 35;
pub const TOTAL_ROWS: u8 = 4;
const WALK_SPEED: f32 = 4.0;
const FROWN_SECONDS: f32 = 1.0;
const BURROW_BLINK_SECONDS: f32 = 1.0;
const BURROW_STEP_SECONDS: f32 = 0.14;
const HIDE_SECONDS: f32 = 5.0;
const FRAME_SECONDS: f32 = 0.20;
const STARTLE_RADIUS: f32 = 30.0;
const WIDTH: f32 = 7.0;
const WALK_SEQUENCE: [&str; 4] = ["a", "primary", "b", "primary"];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MushroomState {
    Walking,
    Frowning,
    BurrowBlink,
    Burrowing,
    Hidden,
    Emerging,
}

pub struct Mushroom {
    /// World-space left edge.
    pub x: f32,
    pub world_row: i32,
    pub dir: i32,
    pub timer: f32,
    pub visible_rows: u8,
    pub state: MushroomState,
    anim_accum: f32,
    frame: usize,
}

impl Mushroom {
    pub fn new(start_x: f32) -> Self {
        Mushroom {
            x: start_x,
            world_row: ACTOR_ROW,
            dir: 1,
            timer: 0.0,
            visible_rows: TOTAL_ROWS,
            state: MushroomState::Walking,
            anim_accum: 0.0,
            frame: 0,
        }
    }

    pub fn update(&mut self, dt: f32, _player_x: i32, _player_row: i32) {
        let dt = dt.clamp(0.0, 0.1);
        match self.state {
            MushroomState::Walking => {
                self.x += self.dir as f32 * WALK_SPEED * dt;
                if self.dir > 0 && self.x > WORLD_W as f32 {
                    self.x = -(WIDTH - 1.0);
                } else if self.dir < 0 && self.x + WIDTH - 1.0 < 0.0 {
                    self.x = WORLD_W as f32 - 1.0;
                }
                self.anim_accum += dt;
                while self.anim_accum >= FRAME_SECONDS {
                    self.anim_accum -= FRAME_SECONDS;
                    self.frame = (self.frame + 1) % WALK_SEQUENCE.len();
                }
            }
            MushroomState::Frowning => {
                self.timer -= dt;
                if self.timer <= 0.0 {
                    self.state = MushroomState::BurrowBlink;
                    self.visible_rows = TOTAL_ROWS.saturating_sub(1).max(1);
                    self.timer = BURROW_BLINK_SECONDS;
                }
            }
            MushroomState::BurrowBlink => {
                self.timer -= dt;
                if self.timer <= 0.0 {
                    self.state = MushroomState::Burrowing;
                    self.timer = 0.0;
                }
            }
            MushroomState::Burrowing => {
                self.timer += dt;
                while self.timer >= BURROW_STEP_SECONDS && self.visible_rows > 0 {
                    self.timer -= BURROW_STEP_SECONDS;
                    self.visible_rows -= 1;
                }
                if self.visible_rows == 0 {
                    self.state = MushroomState::Hidden;
                    self.timer = HIDE_SECONDS;
                }
            }
            MushroomState::Hidden => {
                self.timer -= dt;
                if self.timer <= 0.0 {
                    self.state = MushroomState::Emerging;
                    self.visible_rows = 1;
                    self.timer = 0.0;
                }
            }
            MushroomState::Emerging => {
                self.timer += dt;
                while self.timer >= BURROW_STEP_SECONDS && self.visible_rows < TOTAL_ROWS {
                    self.timer -= BURROW_STEP_SECONDS;
                    self.visible_rows += 1;
                }
                if self.visible_rows >= TOTAL_ROWS {
                    self.state = MushroomState::Walking;
                    self.visible_rows = TOTAL_ROWS;
                }
            }
        }
    }

    /// A thrown pebble landing nearby starts the burrow chain.
    pub fn startle_from(&mut self, world_x: f32, player_row: i32) {
        if (self.world_row - player_row).abs() > 10 || (world_x - self.x).abs() > STARTLE_RADIUS {
            return;
        }
        if self.state == MushroomState::Walking {
            self.state = MushroomState::Frowning;
            self.timer = FROWN_SECONDS;
            self.visible_rows = TOTAL_ROWS;
        }
    }

    pub fn draw(&self, canvas: &mut Canvas, data: &Data, ctx: &FrameContext) {
        if self.state == MushroomState::Hidden || self.visible_rows == 0 {
            return;
        }
        let Some(mushroom) = data.opponent("mushroom_baby") else {
            return;
        };
        let frame = WALK_SEQUENCE[self.frame % WALK_SEQUENCE.len()];
        let (art, mask) = mushroom
            .variants
            .get(frame)
            .map(|s| (&s.art, &s.mask))
            .unwrap_or((&mushroom.art, &mushroom.mask));
        let total = art.len();
        let visible = (self.visible_rows as usize).min(total);
        if visible == 0 {
            return;
        }

        let frown = matches!(
            self.state,
            MushroomState::Frowning | MushroomState::BurrowBlink
        );
        let blink = !no_blink() && ((ctx.time + 0.45) % 3.7) < 0.14;
        let mut base_art: Vec<String> = art.to_vec();
        // The walking mushroom uses house #14's hat band, not the plain rack art.
        if base_art.len() > 1 {
            let chars: Vec<char> = base_art[1].chars().collect();
            if chars.len() >= 5 {
                let mut row: String = chars[..2].iter().collect();
                row.push_str("╺◇╸");
                row.extend(chars[5..].iter());
                base_art[1] = row;
            }
        }
        let mut rows: Vec<String> = base_art.iter().take(visible).cloned().collect();
        for row in &mut rows {
            if frown {
                *row = row.replace('◡', "◠");
            }
            if blink {
                *row = row.replace('◎', "·");
            }
        }
        let width = rows.iter().map(|r| r.chars().count()).max().unwrap_or(0) as i32;
        let ground_start = depth::window_start(ctx.row);
        let base_y = ctx.horizon + (self.world_row - ground_start);
        let top = base_y - (visible as i32 - 1);
        let x = self.x.round() as i32 - ctx.camera_x;
        if x + width <= 0 || x >= SCREEN_W {
            return;
        }
        if top + visible as i32 <= ctx.horizon || top > SCREEN_H - 1 {
            return;
        }
        let colors = ambient_colors(data);
        canvas.sprite(x, top, &rows, mask, &colors, WHITE);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn advance(m: &mut Mushroom, seconds: f32) {
        let mut left = seconds;
        while left > 0.0 {
            let step = left.min(0.05);
            m.update(step, 0, 15);
            left -= step;
        }
    }

    #[test]
    fn walking_moves_across_the_world_and_wraps() {
        let mut m = Mushroom::new(WORLD_W as f32 - 0.1);
        assert!(m.state == MushroomState::Walking);
        m.update(0.1, 0, 15);
        assert!(m.x < 0.0, "wrapped to the left edge");
    }

    #[test]
    fn a_pebble_landing_nearby_runs_the_burrow_chain() {
        let mut m = Mushroom::new(466.0);
        m.startle_from(466.0, ACTOR_ROW);
        assert_eq!(m.state, MushroomState::Frowning);

        advance(&mut m, 1.05);
        assert_eq!(m.state, MushroomState::BurrowBlink);

        advance(&mut m, 1.05);
        assert_eq!(m.state, MushroomState::Burrowing);

        let before = m.visible_rows;
        advance(&mut m, 0.60);
        assert!(m.visible_rows < before);
        assert_eq!(m.state, MushroomState::Hidden);

        advance(&mut m, 5.05);
        assert_eq!(m.state, MushroomState::Emerging);
        advance(&mut m, 0.42);
        assert_eq!(m.visible_rows, TOTAL_ROWS);
        assert_eq!(m.state, MushroomState::Walking);
    }

    #[test]
    fn a_far_pebble_does_not_startle() {
        let mut m = Mushroom::new(466.0);
        m.startle_from(600.0, ACTOR_ROW);
        assert_eq!(m.state, MushroomState::Walking);
    }
}
