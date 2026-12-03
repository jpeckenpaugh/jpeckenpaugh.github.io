//! Ambient street actors.
//!
//! These are scene dressing, not the quest NPC: the door Mushy still lives in
//! `scene.rs`. Both actors own their clocks and are updated once per dirty
//! frame with the shared 33 ms tick's elapsed time.

pub mod fairy;
pub mod mushroom;

use std::cell::RefCell;
use std::collections::HashMap;

use crate::canvas::Canvas;
use crate::data::Data;
use crate::frame::FrameContext;
use crate::world::Player;

use fairy::Fairy;
use mushroom::Mushroom;

struct WorldActors {
    mushroom: Mushroom,
    fairy: Fairy,
    last_time: f32,
    started: bool,
    frozen: bool,
}

thread_local! {
    static ACTORS: RefCell<WorldActors> = RefCell::new(WorldActors {
        // Initial positions mirror travel_v01: #9 Ave A and #12 Ave A.
        mushroom: Mushroom::new(466.0),
        fairy: Fairy::new(627.0),
        last_time: 0.0,
        started: false,
        frozen: false,
    });
}

/// House 14/16 accent and eye colours used by the ambient actors.
pub(crate) fn ambient_colors(data: &Data) -> HashMap<char, (u8, u8, u8)> {
    let mut colors = data.colors.clone();
    colors.insert('G', (250, 95, 95));
    colors.insert('g', (209, 46, 46));
    colors.insert('B', (95, 250, 151));
    colors.insert('b', (46, 209, 105));
    colors
}

pub(crate) fn no_blink() -> bool {
    matches!(
        std::env::var("LOKARTA_NO_BLINK")
            .unwrap_or_default()
            .trim()
            .to_ascii_lowercase()
            .as_str(),
        "1" | "true" | "yes" | "on"
    )
}

/// A pebble landed here: startle the mushroom into its burrow chain and send
/// the fairy fleeing for a moment. Called by the throw machine on impact.
pub fn startle_at(world_x: f32, row: i32) {
    ACTORS.with(|slot| {
        let mut actors = slot.borrow_mut();
        actors.mushroom.startle_from(world_x, row);
        actors.fairy.startle_from(world_x, row);
    });
}

/// True when the player would walk into an ambient actor. The actors are on
/// the road, so this is a simple same-row AABB check.
pub fn blocked(world_x: i32, row: i32) -> bool {
    ACTORS.with(|slot| {
        let actors = slot.borrow();
        let mushroom = (actors.mushroom.world_row - row).abs() <= 5
            && actors.mushroom.state != mushroom::MushroomState::Hidden
            && (world_x as f32 - actors.mushroom.x).abs() < 6.0;
        let fairy = (actors.fairy.world_row - row).abs() <= 5
            && (world_x as f32 - actors.fairy.x).abs() < 7.0;
        mushroom || fairy
    })
}

/// Update and draw both ambient actors. The mushroom patrols around house #9
/// and burrows when the player gets close; the fairy crosses Ave A.
pub fn draw(canvas: &mut Canvas, data: &Data, player: &Player, ctx: &FrameContext) {
    ACTORS.with(|slot| {
        let mut actors = slot.borrow_mut();
        if !actors.started {
            let warmup = std::env::var("LOKARTA_ACTOR_WARMUP")
                .ok()
                .and_then(|raw| raw.trim().parse::<f32>().ok())
                .unwrap_or(0.0);
            if warmup > 0.0 {
                let steps = (warmup / 0.05).round().max(0.0) as usize;
                for _ in 0..steps {
                    actors.mushroom.update(0.05, player.x, player.row);
                    actors.fairy.update(0.05);
                }
                actors.frozen = true;
            }
            actors.started = true;
        }
        let dt = if actors.frozen {
            0.0
        } else if actors.started {
            (ctx.time - actors.last_time).clamp(0.0, 0.1)
        } else {
            0.0
        };
        actors.last_time = ctx.time;
        if !actors.frozen {
            actors.mushroom.update(dt, player.x, player.row);
            actors.fairy.update(dt);
        }
        actors.mushroom.draw(canvas, data, ctx);
        actors.fairy.draw(canvas, data, ctx);
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ambient_actors_block_the_player_at_their_world_positions() {
        assert!(blocked(466, 35), "mushroom home is solid");
        assert!(blocked(627, 31), "fairy start is solid");
        assert!(!blocked(550, 35), "road centre is clear");
    }
}
