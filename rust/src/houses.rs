//! Avenue houses: facades, address labels, window occupants, and window props.
//!
//! The layout mirrors `travel_v01`'s mushroom/fairy house bands. The facade is
//! the richer `house_02` object: two window openings marked `?` in its colour
//! mask, a central door, and an awning. Each facade gets a label derived from
//! its world-x band (`#7`..`#11` on Ave A), occupants placed *inside* the mask
//! openings, and (on #10) the vial rack. House culling stays row-based: a
//! facade only draws when the player is on its avenue.

use crate::canvas::{Canvas, BROWN, WHITE};
use crate::data::{Data, Sprite};
use crate::frame::FrameContext;
use crate::frame::ROAD_CENTER_WORLD;
use crate::world::{SCREEN_W, WORLD_W};

/// World-x spacing used by the street's house chain.
pub const HOUSE_SPACING: i32 = 54;
/// Facade width (`house_02`), used to leave a road corridor.
pub const HOUSE_WIDTH: i32 = 32;
/// The door house sits immediately west of the road; its east neighbour is
/// immediately east, leaving a 22-column road corridor at the world centre.
pub const DOOR_HOUSE_WX: i32 = ROAD_CENTER_WORLD - 43;

/// House slots around the central road corridor. #10 is the door house, #11
/// its east neighbour, then numbering continues outward in both directions.
pub fn house_slots() -> Vec<i32> {
    let mut slots = vec![DOOR_HOUSE_WX, DOOR_HOUSE_WX + 54];
    let mut left = DOOR_HOUSE_WX - HOUSE_SPACING;
    while left > -HOUSE_WIDTH {
        slots.push(left);
        left -= HOUSE_SPACING;
    }
    let mut right = DOOR_HOUSE_WX + 54 + HOUSE_SPACING;
    while right < WORLD_W {
        slots.push(right);
        right += HOUSE_SPACING;
    }
    slots.sort_unstable();
    slots
}

pub fn house_number(wx: i32) -> i32 {
    let slots = house_slots();
    let door = slots.iter().position(|w| *w == DOOR_HOUSE_WX).unwrap_or(0) as i32;
    let index = slots.iter().position(|w| *w == wx).unwrap_or(door as usize) as i32;
    (10 + (index - door)).clamp(1, 20)
}

/// Avenue suffix for a house row. `travel_v01` only names Ave A/B/C, while
/// Main Street is the starting band.
pub fn avenue_name(avenue_row: i32) -> &'static str {
    if avenue_row >= 90 {
        "Ave C"
    } else if avenue_row >= 50 {
        "Ave B"
    } else if avenue_row >= 30 {
        "Ave A"
    } else {
        "Main St"
    }
}

pub fn house_label(wx: i32, avenue_row: i32) -> String {
    format!("[#{} {}]", house_number(wx), avenue_name(avenue_row))
}

/// A focal house behind the spawn, so the player starts in front of their
/// house (as in world_story_v01) instead of on an empty stretch of road.
fn draw_home(canvas: &mut Canvas, data: &Data, ctx: &FrameContext) {
    if ctx.row >= 25 {
        return;
    }
    let Some(house) = data.obj("house_02").or_else(|| data.obj("house")) else {
        return;
    };
    let height = house.art.len() as i32;
    let base = ctx.horizon + 8;
    let top = base - (height - 1);
    let sx = ctx.road_center_screen - HOUSE_WIDTH / 2;
    if sx + HOUSE_WIDTH > 0 && sx < SCREEN_W {
        canvas.sprite(sx, top, &house.art, &house.mask, &data.colors, BROWN);
        canvas.put(sx + HOUSE_WIDTH / 2, base - 3, '◎', (240, 200, 120));
    }
}

pub fn draw(canvas: &mut Canvas, data: &Data, ctx: &FrameContext) {
    let Some(house) = data.obj("house_02").or_else(|| data.obj("house")) else {
        return;
    };
    draw_home(canvas, data, ctx);
    let height = house.art.len() as i32;
    let top = ctx.ground_base - (height - 1);
    for wx in house_slots() {
        let sx = wx - ctx.camera_x;
        if sx > -40 && sx < SCREEN_W {
            if let Some(avenue_row) = visible_avenue_row(wx, ctx.row) {
                draw_facade(canvas, data, house, sx, top, wx, ctx);

                let label = house_label(wx, avenue_row);
                let lx = sx + (32 - label.chars().count() as i32) / 2;
                if avenue_row >= 30 && top > 0 && sx > -16 {
                    // Labels sit on the horizon row; clear the strip first so
                    // ground scatter does not speckle the text.
                    canvas.fill(lx, top - 1, label.chars().count() as i32, 1, ' ', WHITE);
                    canvas.text(lx, top - 1, &label, WHITE);
                }
            }
        }
    }
}

/// Depth bands a facade belongs to. Most houses live on one avenue; the first
/// facade is shared by Main Street and Ave A so both starts have a neighbor.
/// #11 sits east of the door so Ave A reads as facades on both sides, as in
/// `travel_v01` (its left/right bands meet at the #10/#11 pair).
fn house_avenues(wx: i32) -> &'static [i32] {
    // The door pair lives on Ave A (row 30, matching travel_v01's trigger
    // row). Main Street gets the focal home house instead.
    if wx == DOOR_HOUSE_WX || wx == DOOR_HOUSE_WX + 54 {
        &[30]
    } else if (wx - ROAD_CENTER_WORLD).abs() <= 110 {
        &[30]
    } else if wx >= 650 {
        &[50]
    } else {
        &[15]
    }
}

/// Nearest matching avenue, keeping the original `|row - player.row| <= 20`
/// cull. Choosing one row keeps the shared first facade from drawing twice when
/// the depth bands overlap.
fn visible_avenue_row(wx: i32, row: i32) -> Option<i32> {
    house_avenues(wx)
        .iter()
        .copied()
        .filter(|r| (*r - row).abs() <= 10)
        .min_by_key(|r| (*r - row).abs())
}

/// Draw the facade, leaving `?` window cells blank, then place occupants/props
/// into those openings. This mirrors `draw_house_sprite` in `travel_v01`.
fn draw_facade(
    canvas: &mut Canvas,
    data: &Data,
    house: &Sprite,
    sx: i32,
    top: i32,
    wx: i32,
    ctx: &FrameContext,
) {
    let number = house_number(wx);
    let windows = window_rects(&house.mask);

    for (dy, line) in house.art.iter().enumerate() {
        let mask_line = house.mask.get(dy).map(String::as_str).unwrap_or("");
        for (dx, ch) in line.chars().enumerate() {
            if ch == ' ' {
                continue;
            }
            let key = mask_line.chars().nth(dx).unwrap_or(' ');
            // '?' is an occupant window: the occupant or prop is drawn below.
            if key == '?' {
                continue;
            }
            let color = data.colors.get(&key).copied().unwrap_or(BROWN);
            canvas.put(sx + dx as i32, top + dy as i32, ch, color);
        }
    }

    let blink = ((ctx.time + number as f32 * 0.37) % 4.2) < 0.16;
    let Some(left) = windows.first() else {
        return;
    };

    // `travel_v01` bands the avenue: mushrooms occupy houses 1–10, fairies
    // 11–20. Only the first window gets an occupant.
    draw_occupant(
        canvas,
        data,
        house,
        sx,
        top,
        *left,
        if number <= 10 {
            "mushroom_baby"
        } else {
            "fairy_baby"
        },
        blink,
    );

    // #10 is the vial house: the rack cools in the second window.
    if number == 10 {
        let right = windows.get(1).copied().unwrap_or(*left);
        draw_object(canvas, data, house, sx, top, right, "vials", 1);
    }
}

/// Bounding boxes of contiguous `?` patches in a house mask, left to right.
/// `house_02` has exactly two (the windows); the helper stays general so props
/// can be placed into any future facade.
fn window_rects(mask: &[String]) -> Vec<(i32, i32, i32, i32)> {
    let mut cells: Vec<(i32, i32)> = Vec::new();
    for (r, line) in mask.iter().enumerate() {
        for (c, ch) in line.chars().enumerate() {
            if ch == '?' {
                cells.push((c as i32, r as i32));
            }
        }
    }
    cells.sort_unstable();
    let mut rects: Vec<(i32, i32, i32, i32)> = Vec::new();
    for (c, r) in cells {
        match rects.last_mut() {
            Some(rect) if c <= rect.1 + 1 => {
                rect.1 = rect.1.max(c);
                rect.0 = rect.0.min(c);
                rect.2 = rect.2.min(r);
                rect.3 = rect.3.max(r);
            }
            _ => rects.push((c, c, r, r)),
        }
    }
    rects
}

fn draw_occupant(
    canvas: &mut Canvas,
    data: &Data,
    house: &Sprite,
    sx: i32,
    top: i32,
    window: (i32, i32, i32, i32),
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
    overlay_window(canvas, data, house, sx, top, window, art, mask, 1, blink);
}

fn draw_object(
    canvas: &mut Canvas,
    data: &Data,
    house: &Sprite,
    sx: i32,
    top: i32,
    window: (i32, i32, i32, i32),
    id: &str,
    floor_offset: i32,
) {
    let Some(obj) = data.obj(id) else {
        return;
    };
    // Objects with their own art/mask are placed like a small occupant.
    overlay_window(
        canvas,
        data,
        house,
        sx,
        top,
        window,
        &obj.art,
        &obj.mask,
        floor_offset,
        false,
    );
}

/// Place sprite art centered in a window, resting one row above its bottom.
/// Only cells whose house-mask key is `?` are drawn, so occupants are clipped
/// by the opening exactly as in the Python composer.
fn overlay_window(
    canvas: &mut Canvas,
    data: &Data,
    house: &Sprite,
    sx: i32,
    top: i32,
    window: (i32, i32, i32, i32),
    art: &[String],
    mask: &[String],
    floor_offset: i32,
    blink: bool,
) {
    let (min_c, max_c, _min_r, max_r) = window;
    let art_h = art.len() as i32;
    let art_w = art.iter().map(|r| r.chars().count()).max().unwrap_or(0) as i32;
    if art_h == 0 || art_w == 0 {
        return;
    }
    let center = min_c + (max_c - min_c + 1) / 2;
    let local_x0 = center - art_w / 2;
    let local_y0 = max_r - floor_offset.max(0) - (art_h - 1);
    for (r, line) in art.iter().enumerate() {
        let mask_line = mask.get(r).map(String::as_str).unwrap_or("");
        for (c, ch) in line.chars().enumerate() {
            if ch == ' ' {
                continue;
            }
            let lx = local_x0 + c as i32;
            let ly = local_y0 + r as i32;
            if lx < min_c || lx > max_c {
                continue;
            }
            if house
                .mask
                .get(ly as usize)
                .and_then(|m| m.chars().nth(lx as usize))
                != Some('?')
            {
                continue;
            }
            let key = mask_line.chars().nth(c).unwrap_or(' ');
            let color = data.colors.get(&key).copied().unwrap_or(WHITE);
            let glyph = if blink { blink_glyph(ch) } else { ch };
            canvas.put(sx + lx, top + ly, glyph, color);
        }
    }
}

fn blink_glyph(ch: char) -> char {
    match ch {
        '◎' => '·',
        '◉' => '·',
        other => other,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ave_a_house_numbers_match_the_door_band() {
        assert_eq!(house_label(DOOR_HOUSE_WX, 30), "[#10 Ave A]");
        assert_eq!(house_label(DOOR_HOUSE_WX + 54, 30), "[#11 Ave A]");
        assert_eq!(house_label(DOOR_HOUSE_WX - HOUSE_SPACING, 30), "[#9 Ave A]");
    }

    #[test]
    fn house_numbers_stay_in_range() {
        let slots = house_slots();
        assert!(house_number(*slots.first().unwrap()) >= 1);
        assert!(house_number(*slots.last().unwrap()) <= 20);
        assert!(house_label(3, 15).ends_with("Main St]"));
    }

    #[test]
    fn shared_first_facade_picks_one_avenue_per_depth() {
        assert_eq!(super::house_number(DOOR_HOUSE_WX), 10);
        assert_eq!(super::house_number(DOOR_HOUSE_WX + 54), 11);
        assert_eq!(visible_avenue_row(DOOR_HOUSE_WX, 30), Some(30));
        assert_eq!(visible_avenue_row(DOOR_HOUSE_WX, 15), None);
        assert_eq!(visible_avenue_row(3, 15), Some(15));
        assert!(super::house_slots().iter().all(|wx| {
            (*wx + HOUSE_WIDTH <= ROAD_CENTER_WORLD - 10) || (*wx >= ROAD_CENTER_WORLD + 10)
        }));
    }

    #[test]
    fn house_02_has_two_window_openings() {
        let data = Data::load().expect("assets");
        let house = data.obj("house_02").expect("house_02 art");
        let rects = window_rects(&house.mask);
        assert_eq!(rects.len(), 2, "left and right windows");
        assert!(rects[0].1 < rects[1].0, "windows are ordered left to right");
    }
}
