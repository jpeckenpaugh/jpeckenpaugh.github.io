//! Scene composition.
//!
//! The one place that knows layer order: sky → horizon backside → ground →
//! horizon foreground → flowers → houses → actors → player → HUD. Each layer
//! is a separate call so later machines can grow without touching `world`
//! state.

use std::collections::HashSet;

use crate::actors;
use crate::canvas::{Canvas, WHITE};
use crate::data::Data;
use crate::frame::FrameContext;
use crate::ground;
use crate::horizon;
use crate::houses;
use crate::hud;
use crate::props;
use crate::sky;
use crate::throw;
use crate::world::{put_sprite, Player, StreetView, DOOR_X};

/// Capture/debug layer mask. Defaults to `all` so gameplay is unchanged.
#[derive(Clone, Copy)]
pub struct Layers {
    pub sky: bool,
    pub ground: bool,
    pub horizon: bool,
    pub houses: bool,
    pub decor: bool,
    pub player: bool,
    pub ambient: bool,
    pub npc: bool,
    pub hud: bool,
}

impl Layers {
    pub const fn all() -> Self {
        Layers {
            sky: true,
            ground: true,
            horizon: true,
            houses: true,
            decor: true,
            player: true,
            ambient: true,
            npc: true,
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
            horizon: false,
            houses: false,
            decor: false,
            player: false,
            ambient: false,
            npc: false,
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
                    layers.horizon = true;
                    layers.houses = true;
                    layers.decor = true;
                    layers.player = true;
                    layers.ambient = true;
                    layers.npc = true;
                }
                "sky" => layers.sky = true,
                "ground" | "road" => layers.ground = true,
                "horizon" | "treeline" => layers.horizon = true,
                "houses" => layers.houses = true,
                "decor" => layers.decor = true,
                "props" => {
                    layers.horizon = true;
                    layers.houses = true;
                    layers.decor = true;
                }
                "actors" => {
                    layers.player = true;
                    layers.ambient = true;
                    layers.npc = true;
                }
                "player" => layers.player = true,
                "ambient" => layers.ambient = true,
                "npc" => layers.npc = true,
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
        assert!(
            all.sky
                && all.ground
                && all.horizon
                && all.houses
                && all.decor
                && all.player
                && all.ambient
                && all.npc
                && all.hud
        );
        assert!(Layers::from_spec("").hud);
    }

    #[test]
    fn terrain_is_sky_and_ground_only() {
        let layers = Layers::from_spec("terrain");
        assert!(layers.sky);
        assert!(layers.ground);
        assert!(!layers.horizon);
        assert!(!layers.houses);
        assert!(!layers.decor);
        assert!(!layers.player && !layers.ambient && !layers.npc);
        assert!(!layers.hud);
    }

    #[test]
    fn horizon_is_separate_from_houses() {
        let layers = Layers::from_spec("horizon");
        assert!(layers.horizon);
        assert!(!layers.houses);
        assert!(!layers.ground);
    }

    #[test]
    fn props_include_horizon_houses_and_decor() {
        let layers = Layers::from_spec("props");
        assert!(layers.horizon && layers.houses && layers.decor);
        assert!(!layers.player && !layers.ambient && !layers.hud);
    }

    #[test]
    fn named_layers_are_additive() {
        let layers = Layers::from_spec("sky,hud");
        assert!(layers.sky && layers.hud);
        assert!(!layers.ground && !layers.horizon && !layers.player && !layers.ambient);
    }
}

fn prune_blocked_border_trees(items: &mut Vec<props::Item>) {
    let blocked: HashSet<i32> = items
        .iter()
        .filter_map(|item| match &item.kind {
            props::Kind::House { .. } => Some(item.base_y),
            _ => None,
        })
        .flat_map(|base| [base, base + 1])
        .collect();
    if blocked.is_empty() {
        return;
    }
    items.retain(|item| {
        !(item.z_bias == 20
            && matches!(&item.kind, props::Kind::Sprite { .. })
            && blocked.contains(&item.base_y))
    });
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
    // Houses and horizon share one sorted list, as in travel_v01.
    let mut backside = Vec::new();
    let mut foreground = Vec::new();
    if layers.horizon {
        backside.extend(horizon::collect(data, ctx, true));
        foreground.extend(horizon::collect(data, ctx, false));
    }
    if layers.houses {
        houses::update(data, ctx);
        backside.extend(houses::collect(ctx, data, true));
        foreground.extend(houses::collect(ctx, data, false));
    }
    // travel_v01 blocks border treeline sprites on house baselines so a tree
    // never sprouts through a facade window.
    prune_blocked_border_trees(&mut backside);
    prune_blocked_border_trees(&mut foreground);
    backside.sort_by_key(|item| (item.depth, item.z_bias));
    for item in &backside {
        props::draw(canvas, data, ctx, item);
    }
    if layers.ground {
        ground::draw(canvas, data, ctx);
    }
    foreground.sort_by_key(|item| (item.base_y, item.z_bias, item.y, item.x));
    for item in &foreground {
        props::draw(canvas, data, ctx, item);
    }
    if layers.ambient {
        actors::draw(canvas, data, player, ctx);
    }
    if layers.npc {
        draw_quest_mushy(canvas, data, player, view, ctx);
    }
    if layers.player {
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

/// Feet line for actors. `travel_v01` pins the avatar near the bottom of the
/// view (`SCREEN_H - height - 6`); mirroring the resulting foot line keeps the
/// player in the foreground instead of floating at the horizon.
pub(crate) fn actors_feet(ctx: &FrameContext) -> i32 {
    ctx.ground_base - 3
}

fn draw_quest_mushy(
    canvas: &mut Canvas,
    data: &Data,
    player: &Player,
    view: &StreetView,
    ctx: &FrameContext,
) {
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
