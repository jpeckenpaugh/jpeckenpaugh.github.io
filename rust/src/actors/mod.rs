//! Ambient street actors.
//!
//! These are scene dressing, not the quest NPC: the door Mushy still lives in
//! `scene.rs`. Both actors own their clocks and are updated once per dirty
//! frame with the shared 33 ms tick's elapsed time.

pub mod fairy;
pub mod mushroom;

use std::cell::RefCell;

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
}

thread_local! {
    static ACTORS: RefCell<WorldActors> = RefCell::new(WorldActors {
        mushroom: Mushroom::new(84.0),
        // Start east of #11 so the fairy is visible at Ave A's right edge.
        fairy: Fairy::new(170.0),
        last_time: 0.0,
        started: false,
    });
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

/// Update and draw both ambient actors. The mushroom patrols around house #9
/// and burrows when the player gets close; the fairy crosses Ave A.
pub fn draw(canvas: &mut Canvas, data: &Data, player: &Player, ctx: &FrameContext) {
    ACTORS.with(|slot| {
        let mut actors = slot.borrow_mut();
        let dt = if actors.started {
            (ctx.time - actors.last_time).clamp(0.0, 0.1)
        } else {
            actors.started = true;
            0.0
        };
        actors.last_time = ctx.time;
        actors.mushroom.update(dt, player.x, player.row);
        actors.fairy.update(dt);
        actors.mushroom.draw(canvas, data, player.row, ctx);
        actors.fairy.draw(canvas, data, player.row, ctx);
    });
}
