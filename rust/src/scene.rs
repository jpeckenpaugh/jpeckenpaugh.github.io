//! Scene composition.
//!
//! The one place that knows layer order: sky → treeline → houses → ground →
//! flowers → actors → player → HUD. Each layer is a separate call so later
//! machines (houses, actors, HUD) can grow without touching `world` state.

use crate::actors;
use crate::canvas::{Canvas, GREEN, WHITE};
use crate::data::Data;
use crate::depth;
use crate::frame::FrameContext;
use crate::ground;
use crate::houses;
use crate::hud;
use crate::sky;
use crate::throw;
use crate::world::{put_sprite, Player, StreetView, DOOR_X, SCREEN_H, SCREEN_W, WORLD_W};

/// Capture/debug layer mask. Defaults to `all` so gameplay is unchanged.
#[derive(Clone, Copy)]
pub struct Layers {
    pub sky: bool,
    pub ground: bool,
    pub props: bool,
    pub actors: bool,
    pub hud: bool,
}

impl Layers {
    pub const fn all() -> Self {
        Layers {
            sky: true,
            ground: true,
            props: true,
            actors: true,
            hud: true,
        }
    }

    pub fn from_env() -> Self {
        Self::from_spec(&std::env::var("LOKARTA_LAYERS").unwrap_or_else(|_| "all".into()))
    }

    pub fn from_spec(spec: &str) -> Self {
        let raw = spec.trim().to_ascii_lowercase();
        if raw.is_empty() || raw.split(',').any(|part| part.trim() == "all") {
            return Self::all();
        }
        let mut layers = Layers {
            sky: false,
            ground: false,
            props: false,
            actors: false,
            hud: false,
        };
        for part in raw.split(',') {
            match part.trim() {
                "terrain" => {
                    layers.sky = true;
                    layers.ground = true;
                }
                "world" => {
                    layers.sky = true;
                    layers.ground = true;
                    layers.props = true;
                    layers.actors = true;
                }
                "sky" => layers.sky = true,
                "ground" | "road" => layers.ground = true,
                "props" => layers.props = true,
                "actors" | "player" => layers.actors = true,
                "hud" => layers.hud = true,
                _ => {}
            }
        }
        layers
    }
}

#[cfg(test)]
mod layer_tests {
    use super::*;

    #[test]
    fn layer_spec_defaults_to_all() {
        let all = Layers::from_spec("all");
        assert!(all.sky && all.ground && all.props && all.actors && all.hud);
        assert!(Layers::from_spec("").hud);
    }

    #[test]
    fn terrain_is_sky_and_ground_only() {
        let layers = Layers::from_spec("terrain");
        assert!(layers.sky);
        assert!(layers.ground);
        assert!(!layers.props);
        assert!(!layers.actors);
        assert!(!layers.hud);
    }

    #[test]
    fn named_layers_are_additive() {
        let layers = Layers::from_spec("sky,hud");
        assert!(layers.sky && layers.hud);
        assert!(!layers.ground && !layers.props && !layers.actors);
    }
}

pub fn draw_world(
    canvas: &mut Canvas,
    data: &Data,
    player: &Player,
    view: &StreetView,
    ctx: &FrameContext,
) {
    let layers = Layers::from_env();
    canvas.clear();
    if layers.sky {
        draw_sky(canvas, data, ctx);
    }
    if layers.ground {
        ground::draw(canvas, data, ctx);
    }
    // Trees and houses are foreground props in travel_v01: both are drawn
    // after the ground rows so their full silhouettes stay visible.
    if layers.props {
        draw_treeline(canvas, data, ctx);
        draw_flowers(canvas, data, ctx);
        houses::draw(canvas, data, ctx);
    }
    if layers.actors {
        draw_actors(canvas, data, player, view, ctx);
        throw::draw(canvas, ctx);
        draw_player(canvas, data, player, view, ctx);
    }
    if layers.hud {
        hud::draw(canvas, data, player, view, ctx);
    }
}

fn draw_sky(canvas: &mut Canvas, data: &Data, ctx: &FrameContext) {
    sky::draw(canvas, data, ctx);
}

fn draw_treeline(canvas: &mut Canvas, data: &Data, ctx: &FrameContext) {
    // Trees line both sides of the north/south street. They are anchored to
    // world rows and projected through the ground window, so walking up/down
    // scrolls them past the player in the opposite direction.
    let variants = ["tree_large", "tree_large_2", "tree_large_3"];
    let start = depth::window_start(ctx.row);
    let end = (start + 30).min(depth::TOTAL);
    let mut i = 0usize;
    let mut wr = start;
    while wr <= end {
        let base = ctx.horizon + (wr - start);
        if base >= 1 && base < SCREEN_H {
            if let Some(tree) = data.obj(variants[i % variants.len()]) {
                let y = base - (tree.art.len() as i32 - 1);
                for side in [-40, 40] {
                    let sx = ctx.road_center_screen + side;
                    if sx > -14 && sx < SCREEN_W {
                        canvas.sprite(sx, y, &tree.art, &tree.mask, &data.colors, GREEN);
                    }
                }
            }
        }
        i += 1;
        wr += 8;
    }
}

fn draw_flowers(canvas: &mut Canvas, data: &Data, ctx: &FrameContext) {
    if let Some(bush) = data.obj("flower_box_small") {
        let mut wx = 20;
        let base = ctx.ground_base - 2;
        while wx < WORLD_W {
            let sx = wx - ctx.camera_x;
            let in_road = (wx - ctx.road_center_world).abs() < 24;
            if !in_road && sx > -8 && sx < SCREEN_W {
                let y = base - (bush.art.len() as i32 - 1);
                canvas.sprite(sx, y, &bush.art, &bush.mask, &data.colors, GREEN);
            }
            wx += 36;
        }
    }
}

/// Feet line for actors. `travel_v01` pins the avatar near the bottom of the
/// view (`SCREEN_H - height - 6`); mirroring the resulting foot line keeps the
/// player in the foreground instead of floating at the horizon.
pub(crate) fn actors_feet(ctx: &FrameContext) -> i32 {
    ctx.ground_base - 3
}

fn draw_actors(
    canvas: &mut Canvas,
    data: &Data,
    player: &Player,
    view: &StreetView,
    ctx: &FrameContext,
) {
    // Ambient mushroom and fairy are scene dressing; the door Mushy below is
    // the quest NPC and stays independent of their state machines.
    actors::draw(canvas, data, player, ctx);

    // Mushy waits by the door, using the same art as battle.
    let form = if player.mushy_evolved {
        "mushroom_teen"
    } else {
        "mushroom_baby"
    };
    if let Some(mushy) = data.opponent(form) {
        let frame = match view.step {
            1 => "a",
            2 => "b",
            _ => "primary",
        };
        let (art, mask) = match mushy.variants.get(frame) {
            Some(s) => (&s.art, &s.mask),
            None => (&mushy.art, &mushy.mask),
        };
        put_sprite(
            canvas,
            data,
            DOOR_X - 14 - ctx.camera_x,
            actors_feet(ctx),
            art,
            mask,
            WHITE,
            false,
        );
    }
}

fn draw_player(
    canvas: &mut Canvas,
    data: &Data,
    player: &Player,
    view: &StreetView,
    ctx: &FrameContext,
) {
    if let Some(avatar) = data
        .avatar(&player.avatar)
        .or_else(|| data.avatars.values().next())
    {
        let sprite = avatar.pose(view.facing, view.step);
        put_sprite(
            canvas,
            data,
            player.x - ctx.camera_x,
            actors_feet(ctx),
            &sprite.art,
            &sprite.mask,
            WHITE,
            view.blink,
        );
    }
}
