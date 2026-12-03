//! Avenue houses: facades, address labels, window occupants, and window props.
//!
//! The layout mirrors `travel_v01.build_crossroad_house_sprites`: six avenue
//! bands (A–F), twenty `house_02` facades each, placed relative to the road at
//! their depth. Facades use the same `horizon_depth_state` projection as the
//! horizon treeline, so they stay anchored to their world row as the player
//! travels up and down.

use std::cell::RefCell;
use std::collections::HashMap;

use crate::canvas::{Canvas, BROWN, GREEN, WHITE};
use crate::data::{Data, Sprite};
use crate::depth;
use crate::frame::FrameContext;
use crate::ground;
use crate::world::{SCREEN_H, SCREEN_W};

/// Facade width (`house_02`), used to leave a road corridor.
pub const HOUSE_WIDTH: i32 = 32;

#[derive(Clone)]
struct VariantColors {
    accent_bright: (u8, u8, u8),
    accent_base: (u8, u8, u8),
    eye_bright: (u8, u8, u8),
    eye_base: (u8, u8, u8),
}

#[derive(Clone)]
struct HouseVariant {
    mushroom: VariantColors,
    fairy: VariantColors,
    hat_band: String,
}

#[derive(Clone)]
struct TreeSpec {
    object_id: String,
    depth: i32,
    road_anchor: String,
    road_offset: i32,
    width: i32,
    height: i32,
}

#[derive(Default)]
struct HouseLayout {
    variants: HashMap<i32, HouseVariant>,
    trees: Vec<TreeSpec>,
}

thread_local! {
    static LAYOUT: RefCell<Option<HouseLayout>> = const { RefCell::new(None) };
}

fn with_layout<F: FnOnce(&HouseLayout)>(data: &Data, f: F) {
    LAYOUT.with(|cell| {
        let mut slot = cell.borrow_mut();
        let layout = slot.get_or_insert_with(|| load_layout(data));
        f(layout);
    });
}

fn load_layout(data: &Data) -> HouseLayout {
    let path = data
        .root
        .join("docs")
        .join("data")
        .join("house_layout.json");
    let Ok(text) = std::fs::read_to_string(path) else {
        return HouseLayout::default();
    };
    let Ok(value) = serde_json::from_str::<serde_json::Value>(&text) else {
        return HouseLayout::default();
    };
    let mut layout = HouseLayout::default();

    let rgb = |v: Option<&serde_json::Value>| -> Option<(u8, u8, u8)> {
        let a = v?.as_array()?;
        Some((
            a.first()?.as_u64()? as u8,
            a.get(1)?.as_u64()? as u8,
            a.get(2)?.as_u64()? as u8,
        ))
    };
    let colors = |v: &serde_json::Value| -> Option<VariantColors> {
        Some(VariantColors {
            accent_bright: rgb(v.get("accent_bright"))?,
            accent_base: rgb(v.get("accent_base"))?,
            eye_bright: rgb(v.get("eye_bright"))?,
            eye_base: rgb(v.get("eye_base"))?,
        })
    };

    if let Some(variants) = value.get("variants").and_then(|v| v.as_object()) {
        for (key, entry) in variants {
            let Ok(number) = key.parse::<i32>() else {
                continue;
            };
            let (Some(mushroom), Some(fairy)) = (
                entry.get("mushroom").and_then(colors),
                entry.get("fairy").and_then(colors),
            ) else {
                continue;
            };
            let hat = entry
                .get("mushroom")
                .and_then(|m| m.get("hat_band"))
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            layout.variants.insert(
                number,
                HouseVariant {
                    mushroom,
                    fairy,
                    hat_band: hat,
                },
            );
        }
    }

    if let Some(trees) = value.get("interhouse_trees").and_then(|v| v.as_array()) {
        for item in trees {
            let Some(object_id) = item.get("object_id").and_then(|v| v.as_str()) else {
                continue;
            };
            layout.trees.push(TreeSpec {
                object_id: object_id.to_string(),
                depth: item
                    .get("horizon_depth")
                    .and_then(|v| v.as_i64())
                    .unwrap_or(0) as i32,
                road_anchor: item
                    .get("road_anchor")
                    .and_then(|v| v.as_str())
                    .unwrap_or("start")
                    .to_string(),
                road_offset: item
                    .get("road_offset")
                    .and_then(|v| v.as_i64())
                    .unwrap_or(0) as i32,
                width: item.get("width").and_then(|v| v.as_i64()).unwrap_or(0) as i32,
                height: item.get("height").and_then(|v| v.as_i64()).unwrap_or(0) as i32,
            });
        }
    }
    layout
}

fn variant_colors(
    data: &Data,
    variant: Option<&HouseVariant>,
    mushroom: bool,
) -> HashMap<char, (u8, u8, u8)> {
    let mut colors = data.colors.clone();
    if let Some(variant) = variant {
        let v = if mushroom {
            &variant.mushroom
        } else {
            &variant.fairy
        };
        colors.insert('G', v.accent_bright);
        colors.insert('g', v.accent_base);
        colors.insert('B', v.eye_bright);
        colors.insert('b', v.eye_base);
    }
    colors
}

fn house_time(ctx: &FrameContext) -> f32 {
    let warmup = std::env::var("LOKARTA_ACTOR_WARMUP")
        .ok()
        .and_then(|v| v.trim().parse::<f32>().ok())
        .unwrap_or(0.0);
    ctx.time + warmup
}

#[derive(Clone)]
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

enum DrawItem {
    House(HouseSpec),
    Tree(TreeSpec),
}

pub fn draw_backside(canvas: &mut Canvas, data: &Data, ctx: &FrameContext) {
    with_layout(data, |layout| draw_pass(canvas, data, ctx, layout, true));
}

pub fn draw_foreground(canvas: &mut Canvas, data: &Data, ctx: &FrameContext) {
    with_layout(data, |layout| draw_pass(canvas, data, ctx, layout, false));
}

fn draw_pass(
    canvas: &mut Canvas,
    data: &Data,
    ctx: &FrameContext,
    layout: &HouseLayout,
    backside: bool,
) {
    let Some(house) = data.obj("house_02").or_else(|| data.obj("house")) else {
        return;
    };
    let height = house.art.len() as i32;
    let hidden = depth::hidden_ground_rows(ctx.row);
    let ground_top = ctx.horizon;
    let specs = house_specs();
    let mut items: Vec<(i32, i32, i32, i32, DrawItem)> = Vec::new();

    for spec in specs {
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
        items.push((y_base, top, sx, spec.depth, DrawItem::House(spec)));
    }

    for tree in &layout.trees {
        let (is_backside, y_base) = depth::horizon_depth_state(tree.depth, hidden, ground_top);
        if is_backside != backside {
            continue;
        }
        let y_base = y_base.max(ground_top);
        let distance = (y_base - ground_top).max(0);
        let road_width = ground::road_width_for_horizon_distance(distance);
        let road_start = ctx.road_center_world - road_width / 2;
        let road_end = road_start + road_width - 1;
        let sx = if tree.road_anchor == "end" {
            road_end + tree.road_offset - ctx.camera_x
        } else {
            road_start + tree.road_offset - ctx.camera_x
        };
        let top = y_base - (tree.height - 1);
        if sx + tree.width <= 0 || sx >= SCREEN_W || top + tree.height <= 0 || top >= SCREEN_H {
            continue;
        }
        items.push((y_base, top, sx, tree.depth, DrawItem::Tree(tree.clone())));
    }

    if backside {
        items.sort_by_key(|(_y, _top, _x, depth, _item)| *depth);
    } else {
        items.sort_by_key(|(y, top, x, _depth, _item)| (*y, *top, *x));
    }

    for (_y, top, sx, _depth, item) in items {
        match item {
            DrawItem::House(spec) => {
                draw_facade(canvas, data, house, sx, top, spec.number, ctx, layout);
                let label = &spec.label;
                let lx = sx + (HOUSE_WIDTH - label.chars().count() as i32) / 2 - 1;
                let ly = top + ((height - 1).min(5) - 3) + 1;
                if ly >= 0
                    && ly < SCREEN_H
                    && lx + label.chars().count() as i32 > 0
                    && lx < SCREEN_W
                {
                    canvas.fill(lx, ly, label.chars().count() as i32, 1, ' ', WHITE);
                    canvas.text(lx, ly, label, WHITE);
                }
            }
            DrawItem::Tree(tree) => {
                if let Some(obj) = data.obj(&tree.object_id) {
                    canvas.sprite(sx, top, &obj.art, &obj.mask, &data.colors, GREEN);
                }
            }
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
    layout: &HouseLayout,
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
    // 11–20. The occupant patrols across the whole house and is only visible
    // where the house mask exposes a `?` window cell.
    draw_occupant(
        canvas,
        data,
        house,
        sx,
        top,
        number,
        layout.variants.get(&number),
        ctx,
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

#[allow(clippy::too_many_arguments)]
fn draw_occupant(
    canvas: &mut Canvas,
    data: &Data,
    house: &Sprite,
    sx: i32,
    top: i32,
    number: i32,
    variant: Option<&HouseVariant>,
    ctx: &FrameContext,
    blink: bool,
) {
    let mushroom = number <= 10;
    let id = if mushroom {
        "mushroom_baby"
    } else {
        "fairy_baby"
    };
    let Some(opponent) = data.opponent(id) else {
        return;
    };

    let windows = window_rects(&house.mask);
    let (Some(first), Some(last)) = (windows.first(), windows.last()) else {
        return;
    };
    let min_x = first.0;
    let max_x = last.1;
    let time = house_time(ctx);
    let seed = number as f32 * 0.73 + house.art.len() as f32 * 0.11;
    let wave = (time * 0.42 + seed).sin();
    let x_norm = 0.5 + 0.5 * wave;

    let base_art = opponent
        .variants
        .get("primary")
        .map(|s| (&s.art, &s.mask))
        .unwrap_or((&opponent.art, &opponent.mask));
    let occ_w = base_art
        .0
        .iter()
        .map(|r| r.chars().count())
        .max()
        .unwrap_or(0) as i32;
    let occ_h = base_art.0.len() as i32;
    if occ_w == 0 || occ_h == 0 {
        return;
    }

    let span = (max_x - min_x + occ_w).max(1);
    let occ_x0 = min_x - occ_w + 1 + (span as f32 * x_norm) as i32;
    let floor_offset = 1 + ((time * 0.9 + seed).sin().abs() * 2.0) as i32;
    let moving_back = (time * 0.42 + seed).cos() < 0.0;

    let frame = if moving_back && mushroom {
        match ((time * 0.8 + seed) as i32).rem_euclid(3) {
            0 => "back_a",
            1 => "back_b",
            _ => "back_primary",
        }
    } else {
        match ((time * 0.8 + seed) as i32).rem_euclid(3) {
            0 => "a",
            1 => "b",
            _ => "primary",
        }
    };
    let (art, mask) = opponent
        .variants
        .get(frame)
        .map(|s| (&s.art, &s.mask))
        .unwrap_or(base_art);
    let colors = variant_colors(data, variant, mushroom);

    let mut art_rows = art.clone();
    if mushroom {
        if let Some(variant) = variant {
            apply_hat_band(&mut art_rows, &variant.hat_band);
        }
    }

    let occ_y0 = (house.art.len() as i32 - occ_h - floor_offset).max(0);
    for (ly, mask_line) in house.mask.iter().enumerate() {
        for (lx, key) in mask_line.chars().enumerate() {
            if key != '?' {
                continue;
            }
            let lx = lx as i32;
            let ly = ly as i32;
            let ox = lx - occ_x0;
            let oy = ly - occ_y0;
            let glyph = if ox >= 0 && oy >= 0 {
                art_rows
                    .get(oy as usize)
                    .and_then(|row| row.chars().nth(ox as usize))
            } else {
                None
            };
            let Some(glyph) = glyph else {
                continue;
            };
            if glyph == ' ' {
                continue;
            }
            let key = mask
                .get(oy as usize)
                .and_then(|m| m.chars().nth(ox as usize))
                .unwrap_or(' ');
            let color = colors.get(&key).copied().unwrap_or(WHITE);
            let glyph = if blink { blink_glyph(glyph) } else { glyph };
            canvas.put(sx + lx, top + ly, glyph, color);
        }
    }
}

fn apply_hat_band(art: &mut [String], band: &str) {
    if art.len() <= 1 || band.chars().count() != 3 {
        return;
    }
    let chars: Vec<char> = art[1].chars().collect();
    if chars.len() < 5 {
        return;
    }
    let mut row: String = chars[..2].iter().collect();
    row.push_str(band);
    row.extend(chars[5..].iter());
    art[1] = row;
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
