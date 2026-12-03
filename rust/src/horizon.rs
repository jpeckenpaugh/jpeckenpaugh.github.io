//! Horizon composition: the centered player house, its flanking trees, and
//! the left/right border treeline.
//!
//! This mirrors `travel_v01`/`cottage_v04`: world treeline sprites use
//! `anchor_offset` (0..2), border trees use a real `horizon_depth`, and both
//! are projected through `horizon_depth_state`. Backside sprites are drawn
//! before the ground so it can occlude them; foreground sprites are drawn
//! after. That split is what makes the treeline appear to bend around depth.

use std::cell::RefCell;

use crate::canvas::{Canvas, BROWN, GREEN};
use crate::data::Data;
use crate::depth;
use crate::frame::FrameContext;
use crate::ground;
use crate::world::{SCREEN_W, STARTING_CAMERA_X};

const TREE_IDS: [&str; 3] = ["tree_large", "tree_large_2", "tree_large_3"];
const CENTER_OBJECT: &str = "house_02";
const WORLD_SEED: u64 = 6611;
const BORDER_SEED: u64 = 77421;

struct HorizonSprite {
    /// World-space left edge.
    x: i32,
    /// World treeline `anchor_offset` or border `horizon_depth`.
    depth: i32,
    z_bias: i32,
    y_offset: i32,
    width: i32,
    height: i32,
    art: Vec<String>,
    mask: Vec<String>,
    fallback: (u8, u8, u8),
}

pub struct Horizon {
    sprites: Vec<HorizonSprite>,
}

thread_local! {
    static FIELD: RefCell<Option<Horizon>> = const { RefCell::new(None) };
}

pub fn draw_backside(canvas: &mut Canvas, data: &Data, ctx: &FrameContext) {
    with_horizon(data, |horizon| horizon.draw(canvas, data, ctx, true));
}

pub fn draw_foreground(canvas: &mut Canvas, data: &Data, ctx: &FrameContext) {
    with_horizon(data, |horizon| horizon.draw(canvas, data, ctx, false));
}

fn with_horizon<F: FnOnce(&Horizon)>(data: &Data, f: F) {
    FIELD.with(|cell| {
        let mut slot = cell.borrow_mut();
        let horizon = slot.get_or_insert_with(|| Horizon::new(data));
        f(horizon);
    });
}

impl Horizon {
    pub fn new(data: &Data) -> Horizon {
        if parity_mode() {
            if let Some(horizon) = load_parity(data) {
                return horizon;
            }
        }
        generate(data)
    }

    fn draw(&self, canvas: &mut Canvas, data: &Data, ctx: &FrameContext, backside: bool) {
        let hidden = depth::hidden_ground_rows(ctx.row);
        let ground_top = ctx.horizon;
        let mut items: Vec<(i32, i32, i32, i32, &HorizonSprite)> = Vec::new();
        for sprite in &self.sprites {
            if sprite.z_bias == 20 && ground::crossroad_row_phase(sprite.depth).is_some() {
                continue;
            }
            let (is_backside, y_base) =
                depth::horizon_depth_state(sprite.depth, hidden, ground_top);
            if is_backside != backside {
                continue;
            }
            let y_base = y_base.max(ground_top);
            let y0 = y_base - (sprite.height - 1) + sprite.y_offset;
            let x0 = sprite.x - ctx.camera_x;
            if x0 + sprite.width <= 0 || x0 >= SCREEN_W {
                continue;
            }
            items.push((y_base, sprite.z_bias, y0, x0, sprite));
        }

        if backside {
            // True world depth is more reliable than compressed screen Y.
            items.sort_by_key(|(_base, z, _y, _x, sprite)| (sprite.depth, *z));
        } else {
            items.sort_by_key(|(base, z, y, x, _sprite)| (*base, *z, *y, *x));
        }

        for (_base, _z, y, x, sprite) in items {
            canvas.sprite(
                x,
                y,
                &sprite.art,
                &sprite.mask,
                &data.colors,
                sprite.fallback,
            );
        }
    }
}

fn generate(data: &Data) -> Horizon {
    let mut sprites = Vec::new();
    let Some(center) = data.obj(CENTER_OBJECT).or_else(|| data.obj("house")) else {
        return Horizon { sprites };
    };
    let center_width = center
        .art
        .iter()
        .map(|line| line.chars().count())
        .max()
        .unwrap_or(1) as i32;
    let center_x = (SCREEN_W - center_width) / 2;
    if let Some(sprite) = make_sprite(data, CENTER_OBJECT, STARTING_CAMERA_X + center_x, 0, 10, 1) {
        sprites.push(sprite);
    }

    let mut rng = Rng::new(WORLD_SEED);
    let mut left_cursor = center_x - 3;
    let mut right_cursor = center_x + center_width + 2;
    for _ in 0..3 {
        let tree_id = TREE_IDS[rng.below(TREE_IDS.len() as u32) as usize];
        let anchor = rng.below(3) as i32;
        let Some(tree) = data.obj(tree_id) else {
            continue;
        };
        let width = sprite_width(tree) as i32;
        let left_x = left_cursor - width;
        if left_x + width > 0 {
            if let Some(sprite) =
                make_sprite(data, tree_id, STARTING_CAMERA_X + left_x, anchor, 10, 1)
            {
                sprites.push(sprite);
            }
        }
        left_cursor = left_x - (1 + rng.below(4) as i32);
    }
    for _ in 0..3 {
        let tree_id = TREE_IDS[rng.below(TREE_IDS.len() as u32) as usize];
        let anchor = rng.below(3) as i32;
        let Some(tree) = data.obj(tree_id) else {
            continue;
        };
        let width = sprite_width(tree) as i32;
        if right_cursor < SCREEN_W {
            if let Some(sprite) = make_sprite(
                data,
                tree_id,
                STARTING_CAMERA_X + right_cursor,
                anchor,
                10,
                1,
            ) {
                sprites.push(sprite);
            }
        }
        right_cursor += width + 1 + rng.below(4) as i32;
    }

    let mut border_rng = Rng::new(BORDER_SEED);
    for side in ["left", "right"] {
        let mut value = 5 + border_rng.below(3) as i32;
        while value < depth::TOTAL {
            let tree_id = TREE_IDS[border_rng.below(TREE_IDS.len() as u32) as usize];
            let band = border_rng.below(3) as i32;
            let jitter = border_rng.below(3) as i32 - 1;
            let Some(tree) = data.obj(tree_id) else {
                break;
            };
            let width = sprite_width(tree) as i32;
            let screen_x = border_tree_screen_x(side, width, band, jitter);
            if let Some(sprite) =
                make_sprite(data, tree_id, STARTING_CAMERA_X + screen_x, value, 20, 0)
            {
                sprites.push(sprite);
            }
            value += 5 + border_rng.below(3) as i32;
        }
    }

    Horizon { sprites }
}

fn load_parity(data: &Data) -> Option<Horizon> {
    let path = data
        .root
        .join("docs")
        .join("data")
        .join("horizon_layout.json");
    let text = std::fs::read_to_string(path).ok()?;
    let value: serde_json::Value = serde_json::from_str(&text).ok()?;
    let mut sprites = Vec::new();

    for item in value.get("world_treeline")?.as_array()? {
        let id = item.get("object_id")?.as_str()?;
        sprites.push(make_sprite(
            data,
            id,
            item.get("x")?.as_i64()? as i32,
            item.get("anchor_offset")?.as_i64()? as i32,
            10,
            item.get("y_offset")?.as_i64()? as i32,
        )?);
    }
    for item in value.get("border_treeline")?.as_array()? {
        let id = item.get("object_id")?.as_str()?;
        sprites.push(make_sprite(
            data,
            id,
            item.get("x")?.as_i64()? as i32,
            item.get("horizon_depth")?.as_i64()? as i32,
            20,
            0,
        )?);
    }
    Some(Horizon { sprites })
}

fn make_sprite(
    data: &Data,
    id: &str,
    x: i32,
    depth: i32,
    z_bias: i32,
    y_offset: i32,
) -> Option<HorizonSprite> {
    let sprite = data.obj(id)?;
    let fallback = if id.starts_with("house") {
        BROWN
    } else {
        GREEN
    };
    Some(HorizonSprite {
        x,
        depth,
        z_bias,
        y_offset,
        width: sprite_width(sprite) as i32,
        height: sprite.art.len() as i32,
        art: sprite.art.clone(),
        mask: sprite.mask.clone(),
        fallback,
    })
}

fn sprite_width(sprite: &crate::data::Sprite) -> usize {
    sprite
        .art
        .iter()
        .map(|line| line.chars().count())
        .max()
        .unwrap_or(1)
}

fn border_tree_screen_x(side: &str, width: i32, column_band: i32, column_jitter: i32) -> i32 {
    let band = column_band.clamp(0, 2);
    let jitter = column_jitter.clamp(-1, 1);
    if side == "left" {
        (band * 3) + jitter
    } else {
        SCREEN_W - width.max(1) - (band * 3) + jitter
    }
}

fn parity_mode() -> bool {
    ["LOKARTA_PARITY", "LOKARTA_HORIZON_FIXTURE"]
        .iter()
        .any(|key| {
            matches!(
                std::env::var(key)
                    .unwrap_or_default()
                    .trim()
                    .to_ascii_lowercase()
                    .as_str(),
                "1" | "true" | "yes" | "on"
            )
        })
}

/// Tiny deterministic xorshift for normal (non-parity) generation.
struct Rng(u64);

impl Rng {
    fn new(seed: u64) -> Rng {
        Rng(seed.max(1))
    }

    fn next_u32(&mut self) -> u32 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.0 = x;
        (x >> 32) as u32
    }

    fn below(&mut self, n: u32) -> u32 {
        if n == 0 {
            0
        } else {
            self.next_u32() % n
        }
    }
}
