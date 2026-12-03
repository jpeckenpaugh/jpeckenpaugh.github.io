//! The ambient walking mushroom on Ave A.
//!
//! It patrols house #9's stretch of the avenue. When the player comes within
//! eight cells it faces them, frowns, blinks, burrows one sprite row at a time,
//! waits underground, then emerges. The visual uses the same `mushroom_baby`
//! art as the quest NPC, with `visible_rows` clipping the burrow animation.

use crate::canvas::{Canvas, WHITE};
use crate::data::Data;
use crate::frame::FrameContext;
use crate::world::SCREEN_H;

pub const ACTOR_ROW: i32 = 55;
pub const TOTAL_ROWS: u8 = 4;
const PATROL_RADIUS: f32 = 10.0;
const NEAR_RADIUS: f32 = 8.0;
const WALK_SPEED: f32 = 4.0;
const FROWN_SECONDS: f32 = 1.0;
const BURROW_BLINK_SECONDS: f32 = 1.0;
const BURROW_STEP_SECONDS: f32 = 0.14;
const HIDE_SECONDS: f32 = 3.0;
const FRAME_SECONDS: f32 = 0.20;
const WALK_SEQUENCE: [&str; 4] = ["a", "primary", "b", "primary"];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MushroomState {
    Idle,
    Walking,
    Frowning,
    BurrowBlink,
    Burrowing,
    Hidden,
    Emerging,
}

pub struct Mushroom {
    pub x: f32,
    pub home_x: f32,
    pub dir: i32,
    /// State timer, or the burrow/emerge step accumulator.
    pub timer: f32,
    pub visible_rows: u8,
    pub state: MushroomState,
    anim_accum: f32,
    frame: usize,
}

impl Mushroom {
    pub fn new(home_x: f32) -> Self {
        Mushroom {
            x: home_x,
            home_x,
            dir: 1,
            timer: 2.4,
            visible_rows: TOTAL_ROWS,
            state: MushroomState::Walking,
            anim_accum: 0.0,
            frame: 0,
        }
    }

    pub fn update(&mut self, dt: f32, player_x: i32, player_row: i32) {
        let dt = dt.clamp(0.0, 0.1);
        let near =
            (player_row - ACTOR_ROW).abs() <= 10 && (player_x as f32 - self.x).abs() <= NEAR_RADIUS;
        if near && matches!(self.state, MushroomState::Idle | MushroomState::Walking) {
            self.startle(player_x);
        }

        self.anim_accum += dt;
        while self.anim_accum >= FRAME_SECONDS {
            self.anim_accum -= FRAME_SECONDS;
            self.frame = (self.frame + 1) % WALK_SEQUENCE.len();
        }

        match self.state {
            MushroomState::Idle => {
                self.timer -= dt;
                if self.timer <= 0.0 {
                    self.state = MushroomState::Walking;
                    self.timer = 2.4;
                }
            }
            MushroomState::Walking => {
                self.x += self.dir as f32 * WALK_SPEED * dt;
                if self.x > self.home_x + PATROL_RADIUS {
                    self.x = self.home_x + PATROL_RADIUS;
                    self.dir = -1;
                } else if self.x < self.home_x - PATROL_RADIUS {
                    self.x = self.home_x - PATROL_RADIUS;
                    self.dir = 1;
                }
                self.timer -= dt;
                if self.timer <= 0.0 {
                    self.state = MushroomState::Idle;
                    self.timer = 0.8;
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
                    self.state = MushroomState::Idle;
                    self.timer = 1.0;
                }
            }
        }
    }

    fn startle(&mut self, player_x: i32) {
        self.state = MushroomState::Frowning;
        self.timer = FROWN_SECONDS;
        self.visible_rows = TOTAL_ROWS;
        self.dir = if player_x as f32 >= self.x { 1 } else { -1 };
    }

    /// A thrown pebble landing nearby gets the same startle response as a
    /// player walking too close, but only when the mushroom is on the surface.
    pub fn startle_from(&mut self, world_x: f32, player_row: i32) {
        if (ACTOR_ROW - player_row).abs() > 10 {
            return;
        }
        if (world_x - self.x).abs() <= NEAR_RADIUS
            && matches!(self.state, MushroomState::Idle | MushroomState::Walking)
        {
            self.startle(world_x.round() as i32);
        }
    }

    pub fn draw(&self, canvas: &mut Canvas, data: &Data, player_row: i32, ctx: &FrameContext) {
        if (ACTOR_ROW - player_row).abs() > 10
            || self.state == MushroomState::Hidden
            || self.visible_rows == 0
        {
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
        let blink = ((ctx.time + 0.45) % 3.7) < 0.14;
        let mut rows: Vec<String> = art.iter().take(visible).cloned().collect();
        for row in &mut rows {
            if frown {
                *row = row.replace('◡', "◠");
            }
            if blink {
                *row = row.replace('◎', "·");
            }
        }
        let width = rows.iter().map(|r| r.chars().count()).max().unwrap_or(0) as i32;
        let feet = SCREEN_H - 7;
        let top = feet - (total as i32 - 1) + (total - visible) as i32;
        let x = self.x.round() as i32 - ctx.camera_x - width / 2;
        canvas.sprite(x, top, &rows, mask, &data.colors, WHITE);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn advance(m: &mut Mushroom, seconds: f32, player_x: i32) {
        let mut left = seconds;
        while left > 0.0 {
            let step = left.min(0.05);
            m.update(step, player_x, ACTOR_ROW);
            left -= step;
        }
    }

    #[test]
    fn approaching_player_runs_the_full_burrow_chain() {
        let mut m = Mushroom::new(84.0);
        m.update(0.016, 86, ACTOR_ROW);
        assert_eq!(m.state, MushroomState::Frowning);

        advance(&mut m, 1.05, 86);
        assert_eq!(m.state, MushroomState::BurrowBlink);
        let before = m.visible_rows;

        advance(&mut m, 1.05, 86);
        assert_eq!(m.state, MushroomState::Burrowing);
        let before = m.visible_rows;

        advance(&mut m, 0.42, 86);
        assert!(m.visible_rows < before);
        assert_eq!(m.state, MushroomState::Hidden);
        assert_eq!(m.visible_rows, 0);

        advance(&mut m, 3.05, 86);
        assert_eq!(m.state, MushroomState::Emerging);
        advance(&mut m, 0.42, 86);
        assert_eq!(m.visible_rows, TOTAL_ROWS);
        assert!(matches!(
            m.state,
            MushroomState::Idle | MushroomState::Frowning
        ));
    }

    #[test]
    fn a_pebble_landing_nearby_starts_the_frown() {
        let mut m = Mushroom::new(84.0);
        m.startle_from(86.0, ACTOR_ROW);
        assert_eq!(m.state, MushroomState::Frowning);
        let mut far = Mushroom::new(84.0);
        far.startle_from(86.0, ACTOR_ROW + 40);
        assert_eq!(far.state, MushroomState::Walking);
    }

    #[test]
    fn patrol_stays_within_ten_cells_when_the_player_is_far() {
        let mut m = Mushroom::new(84.0);
        for _ in 0..800 {
            m.update(0.05, 0, 15);
            assert!(m.x >= m.home_x - PATROL_RADIUS - 0.01);
            assert!(m.x <= m.home_x + PATROL_RADIUS + 0.01);
        }
    }
}
