//! Shared drawable list for horizon and house sprites.
//!
//! Python puts the focal treeline, houses, and interhouse trees in one list and
//! sorts them together by base row, z-bias, y, and x. Collecting both layers
//! here keeps that ordering without coupling their generation code.

use crate::canvas::Canvas;
use crate::data::Data;
use crate::frame::FrameContext;
use crate::houses;

pub enum Kind {
    Sprite {
        art: Vec<String>,
        mask: Vec<String>,
        fallback: (u8, u8, u8),
    },
    House {
        number: i32,
        label: String,
    },
    Tree {
        object_id: String,
    },
}

pub struct Item {
    pub x: i32,
    pub y: i32,
    pub base_y: i32,
    pub depth: i32,
    pub z_bias: i32,
    pub kind: Kind,
}

pub fn draw(canvas: &mut Canvas, data: &Data, ctx: &FrameContext, item: &Item) {
    match &item.kind {
        Kind::Sprite {
            art,
            mask,
            fallback,
        } => {
            canvas.sprite(item.x, item.y, art, mask, &data.colors, *fallback);
        }
        Kind::Tree { object_id } => {
            if let Some(obj) = data.obj(object_id) {
                canvas.sprite(
                    item.x,
                    item.y,
                    &obj.art,
                    &obj.mask,
                    &data.colors,
                    crate::canvas::GREEN,
                );
            }
        }
        Kind::House { number, label } => {
            houses::draw_house_item(canvas, data, ctx, *number, label, item.x, item.y);
        }
    }
}
