//! Avenue houses: facades, address labels, window occupants, and window props.
//!
//! The layout mirrors `travel_v01.build_crossroad_house_sprites`: six avenue
//! bands (A–F), twenty `house_02` facades each, placed relative to the road at
//! their depth. Facades use the same `horizon_depth_state` projection as the
//! horizon treeline, so they stay anchored to their world row as the player
//! travels up and down.

use crate::canvas::{Canvas, BROWN, WHITE};
use crate::data::{Data, Sprite};
use crate::depth;
use crate::frame::FrameContext;
use crate::ground;
use crate::world::{SCREEN_H, SCREEN_W};

/// Facade width (`house_02`), used to leave a road corridor.
pub const HOUSE_WIDTH: i32 = 32;

struct HouseSpec {
    side_left: bool,
    slot: i32,
    offset: i32,
    /// World depth of the avenue band (`crossroad_start - 3`).
    depth: i32,
    number: i32,
    label: String,
}

/// Mirror `build_crossroad_house_sprites`: houses 1–10 left of the road,
/// 11–20 right of it, one band per 30-row crossroad.
fn house_specs() -> Vec<HouseSpec> {
    let mut specs = Vec::new();
    for (index, crossroad_start) in (30..200).step_by(30).enumerate() {
        let avenue = format!("Ave {}", (b'A' + index as u8) as char);
        let depth = crossroad_start - 3;
        for number in 1..=10 {
            specs.push(HouseSpec {
                side_left: true,
                slot: 10 - number,
                offset: -18 + (number - 1) * 2,
                depth,
                number,
                label: format!("[#{} {}]", number, avenue),
            });
        }
        for number in 11..=20 {
            specs.push(HouseSpec {
                side_left: false,
                slot: number - 11,
                offset: (number - 11) * 2,
                depth,
                number,
                label: format!("[#{} {}]", number, avenue),
            });
        }
    }
    specs
}

pub fn draw_backside(canvas: &mut Canvas, data: &Data, ctx: &FrameContext) {
    draw_pass(canvas, data, ctx, true);
}

pub fn draw_foreground(canvas: &mut Canvas, data: &Data, ctx: &FrameContext) {
    draw_pass(canvas, data, ctx, false);
}

fn draw_pass(canvas: &mut Canvas, data: &Data, ctx: &FrameContext, backside: bool) {
    let Some(house) = data.obj("house_02").or_else(|| data.obj("house")) else {
        return;
    };
    let height = house.art.len() as i32;
    let hidden = depth::hidden_ground_rows(ctx.row);
    let ground_top = ctx.horizon;
    let specs = house_specs();
    let mut items: Vec<(i32, i32, i32, &HouseSpec)> = Vec::new();

    for spec in &specs {
        let (is_backside, y_base) = depth::horizon_depth_state(spec.depth, hidden, ground_top);
        if is_backside != backside {
            continue;
        }
        let y_base = y_base.max(ground_top);
        let distance = (y_base - ground_top).max(0);
        let road_width = ground::road_width_for_horizon_distance(distance);
        let road_start = ctx.road_center_world - road_width / 2;
        let road_end = road_start + road_width - 1;
        let sx = if spec.side_left {
            road_start - HOUSE_WIDTH - 8 - spec.slot * (HOUSE_WIDTH + 12) + spec.offset
                - ctx.camera_x
        } else {
            road_end + 8 + spec.slot * (HOUSE_WIDTH + 12) + spec.offset - ctx.camera_x
        };
        let top = y_base - (height - 1) + 1;
        if sx + HOUSE_WIDTH <= 0 || sx >= SCREEN_W || top + height <= 0 || top >= SCREEN_H {
            continue;
        }
        items.push((y_base, top, sx, spec));
    }

    if backside {
        items.sort_by_key(|(_y, _top, _x, spec)| spec.depth);
    } else {
        items.sort_by_key(|(y, top, x, _spec)| (*y, *top, *x));
    }

    for (_y, top, sx, spec) in items {
        draw_facade(canvas, data, house, sx, top, spec.number, ctx);
        let label = &spec.label;
        let lx = sx + (HOUSE_WIDTH - label.chars().count() as i32) / 2 - 1;
        let ly = top + ((height - 1).min(5) - 3) + 1;
        if ly >= 0 && ly < SCREEN_H && lx + label.chars().count() as i32 > 0 && lx < SCREEN_W {
            canvas.fill(lx, ly, label.chars().count() as i32, 1, ' ', WHITE);
            canvas.text(lx, ly, label, WHITE);
        }
    }
}

/// Draw the facade, leaving `?` window cells blank, then place occupants/props
/// into those openings. This mirrors `draw_house_sprite` in `travel_v01`.
fn draw_facade(
    canvas: &mut Canvas,
    data: &Data,
    house: &Sprite,
    sx: i32,
    top: i32,
    number: i32,
    ctx: &FrameContext,
) {
    let windows = window_rects(&house.mask);

    for (dy, line) in house.art.iter().enumerate() {
        let mask_line = house.mask.get(dy).map(String::as_str).unwrap_or("");
        for (dx, ch) in line.chars().enumerate() {
            let key = mask_line.chars().nth(dx).unwrap_or(' ');
            // '?' is an occupant window: the occupant or prop is drawn below.
            if key == '?' {
                continue;
            }
            let color = data.colors.get(&key).copied().unwrap_or(BROWN);
            // `!` is an opaque space; plain spaces stay transparent.
            if key == '!' {
                canvas.put(sx + dx as i32, top + dy as i32, ' ', color);
                continue;
            }
            if ch == ' ' {
                continue;
            }
            canvas.put(sx + dx as i32, top + dy as i32, ch, color);
        }
    }

    // Python fills every `?` window cell with the occupant or an opaque space,
    // never leaving the ground visible through an empty opening.
    for (min_c, max_c, min_r, max_r) in &windows {
        canvas.fill(
            sx + *min_c,
            top + *min_r,
            max_c - min_c + 1,
            max_r - min_r + 1,
            ' ',
            WHITE,
        );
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
    fn house_specs_match_the_six_avenue_bands() {
        let specs = house_specs();
        assert_eq!(specs.len(), 6 * 20);
        let ave_a: Vec<_> = specs.iter().filter(|s| s.depth == 27).collect();
        assert_eq!(ave_a.len(), 20);
        assert_eq!(ave_a[9].number, 10);
        assert_eq!(ave_a[9].label, "[#10 Ave A]");
        assert_eq!(ave_a[10].number, 11);
        assert_eq!(ave_a[10].label, "[#11 Ave A]");
        assert!(ave_a.iter().all(|s| s.label.ends_with("Ave A]")));
    }

    #[test]
    fn house_bands_use_python_depths() {
        let depths: Vec<i32> = house_specs().iter().map(|s| s.depth).collect();
        for depth in [27, 57, 87, 117, 147, 177] {
            assert!(depths.contains(&depth));
        }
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
