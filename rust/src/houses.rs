//! Avenue houses: facades, address labels, window occupants, and window props.
//!
//! The layout mirrors `travel_v01`'s mushroom/fairy house bands. Each facade
//! gets a label derived from its world-x band (`#7`..`#10` on Ave A), a couple
//! of tiny occupants cropped into the window openings, and (on #10) the vial
//! rack. House culling stays row-based: a facade only draws when the player is
//! on its avenue.

use crate::canvas::{Canvas, BROWN, WHITE, YELLOW};
use crate::data::Data;
use crate::frame::FrameContext;
use crate::world::{SCREEN_W, WORLD_W};

/// World-x spacing used by the street's house chain.
pub const HOUSE_SPACING: i32 = 36;
/// The facade's left edge in screen coordinates, relative to world x.
pub const WINDOW_ROWS: usize = 4;
pub const WINDOW_COLS: usize = 4;

/// House number for a facade. #10 sits at the Mushy door's band (wx=118);
/// numbering runs left-to-right and clamps to the avenue's 1..20 range.
pub fn house_number(wx: i32) -> i32 {
    (7 + (wx - 10) / HOUSE_SPACING).clamp(1, 20)
}

/// Avenue suffix for a house row. `travel_v01` only names Ave A/B/C, while
/// Main Street is the starting band.
pub fn avenue_name(avenue_row: i32) -> &'static str {
    if avenue_row >= 90 {
        "Ave C"
    } else if avenue_row >= 60 {
        "Ave B"
    } else if avenue_row >= 50 {
        "Ave A"
    } else {
        "Main St"
    }
}

pub fn house_label(wx: i32, avenue_row: i32) -> String {
    format!("[#{} {}]", house_number(wx), avenue_name(avenue_row))
}

pub fn draw(canvas: &mut Canvas, data: &Data, ctx: &FrameContext) {
    let Some(house) = data.obj("house") else {
        return;
    };
    let top = ctx.horizon - 10;
    let mut wx = 10;
    while wx < WORLD_W {
        let sx = wx - ctx.camera_x;
        if sx > -26 && sx < SCREEN_W {
            if let Some(avenue_row) = visible_avenue_row(wx, ctx.row) {
                canvas.sprite(sx, top, &house.art, &house.mask, &data.colors, BROWN);
                canvas.put(sx + 12, ctx.horizon - 3, '◎', (240, 200, 120));

                let label = house_label(wx, avenue_row);
                let lx = sx + (25 - label.chars().count() as i32) / 2;
                if top > 0 {
                    canvas.text(lx, top - 1, &label, YELLOW);
                }

                draw_windows(canvas, data, ctx, sx, top, wx);
            }
        }
        wx += HOUSE_SPACING;
    }
}

/// Depth bands a facade belongs to. Most houses live on one avenue; the first
/// facade is shared by Main Street and Ave A so both starts have a neighbor.
fn house_avenues(wx: i32) -> &'static [i32] {
    match wx {
        10 => &[15, 55],
        46 | 82 | 118 => &[55],
        190 => &[75],
        _ => &[15],
    }
}

/// Nearest matching avenue, keeping the original `|row - player.row| <= 20`
/// cull. Choosing one row keeps the shared first facade from drawing twice when
/// the depth bands overlap.
fn visible_avenue_row(wx: i32, row: i32) -> Option<i32> {
    house_avenues(wx)
        .iter()
        .copied()
        .filter(|r| (*r - row).abs() <= 20)
        .min_by_key(|r| (*r - row).abs())
}

fn draw_windows(canvas: &mut Canvas, data: &Data, ctx: &FrameContext, sx: i32, top: i32, wx: i32) {
    let number = house_number(wx);
    let blink = ((ctx.time + number as f32 * 0.37) % 4.2) < 0.16;

    // Left window: alternate mushrooms and fairies by house number.
    let left_is_mushroom = number % 2 == 0;
    draw_occupant(
        canvas,
        data,
        sx + 5,
        top + 6,
        if left_is_mushroom {
            "mushroom_baby"
        } else {
            "fairy_baby"
        },
        blink,
    );

    // #10 is the vial house; everyone else gets a second occupant or a bottle.
    if number == 10 {
        draw_object_window(canvas, data, "vials", sx + 18, top + 5, 5, 2, false);
    } else if number % 3 == 0 {
        let id = if number % 2 == 0 {
            "bottle_4"
        } else {
            "potion_large"
        };
        draw_object_window(canvas, data, id, sx + 18, top + 5, 5, 4, false);
    } else if number % 4 == 1 {
        draw_occupant(canvas, data, sx + 20, top + 6, "fairy_companion", blink);
    } else {
        draw_occupant(
            canvas,
            data,
            sx + 20,
            top + 6,
            if left_is_mushroom {
                "fairy_baby"
            } else {
                "mushroom_baby"
            },
            blink,
        );
    }
}

fn draw_occupant(
    canvas: &mut Canvas,
    data: &Data,
    center_x: i32,
    feet: i32,
    id: &str,
    blink: bool,
) {
    let Some(opponent) = data.opponent(id) else {
        return;
    };
    let (art, mask) = opponent
        .variants
        .get("primary")
        .map(|s| (&s.art, &s.mask))
        .unwrap_or((&opponent.art, &opponent.mask));
    let (rows, mask_rows) = crop(art, mask, WINDOW_COLS, WINDOW_ROWS, blink);
    if rows.is_empty() {
        return;
    }
    let x = center_x - WINDOW_COLS as i32 / 2;
    let y = feet - rows.len() as i32 + 1;
    canvas.sprite(x, y, &rows, &mask_rows, &data.colors, WHITE);
}

fn draw_object_window(
    canvas: &mut Canvas,
    data: &Data,
    id: &str,
    x: i32,
    y: i32,
    cols: usize,
    rows: usize,
    blink: bool,
) {
    let Some(obj) = data.obj(id) else {
        return;
    };
    let (art, mask) = crop(&obj.art, &obj.mask, cols, rows, blink);
    canvas.sprite(x, y, &art, &mask, &data.colors, WHITE);
}

/// Crop a centered window-sized cell out of a larger sprite, preserving mask
/// alignment. This keeps full-size opponent art inside the 4x4 window opening.
fn crop(
    art: &[String],
    mask: &[String],
    w: usize,
    h: usize,
    blink: bool,
) -> (Vec<String>, Vec<String>) {
    let source_w = art.iter().map(|r| r.chars().count()).max().unwrap_or(0);
    let start_col = source_w.saturating_sub(w) / 2;
    let start_row = art.len().saturating_sub(h) / 2;
    let mut rows = Vec::new();
    let mut masks = Vec::new();
    for row in art.iter().skip(start_row).take(h) {
        let mut s: String = row.chars().skip(start_col).take(w).collect();
        if blink {
            s = s.replace('◎', "·");
        }
        rows.push(s);
        let m: String = mask
            .get(start_row + rows.len() - 1)
            .map(|line| line.chars().skip(start_col).take(w).collect())
            .unwrap_or_default();
        masks.push(m);
    }
    (rows, masks)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ave_a_house_numbers_match_the_door_band() {
        assert_eq!(house_label(10, 55), "[#7 Ave A]");
        assert_eq!(house_label(46, 55), "[#8 Ave A]");
        assert_eq!(house_label(82, 55), "[#9 Ave A]");
        assert_eq!(house_label(118, 55), "[#10 Ave A]");
    }

    #[test]
    fn house_numbers_clamp_and_other_avenues_use_their_band() {
        assert_eq!(house_number(-500), 1);
        assert_eq!(house_number(5000), 20);
        assert_eq!(house_label(190, 75), "[#12 Ave B]");
        assert_eq!(house_label(10, 15), "[#7 Main St]");
    }

    #[test]
    fn shared_first_facade_picks_one_avenue_per_depth() {
        assert_eq!(visible_avenue_row(10, 15), Some(15));
        assert_eq!(visible_avenue_row(10, 55), Some(55));
        assert_eq!(visible_avenue_row(46, 15), None);
        assert_eq!(visible_avenue_row(46, 55), Some(55));
    }
}
