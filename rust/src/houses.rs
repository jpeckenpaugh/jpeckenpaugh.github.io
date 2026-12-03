//! Avenue houses: facades, address labels, window occupants, and window props.
//!
//! The layout mirrors `travel_v01.build_crossroad_house_sprites`: six avenue
//! bands (A–F), twenty `house_02` facades each, placed relative to the road at
//! their depth. Facades use the same `horizon_depth_state` projection as the
//! horizon treeline, so they stay anchored to their world row as the player
//! travels up and down.

use std::cell::RefCell;
use std::collections::HashMap;

use crate::canvas::{Canvas, BROWN, WHITE};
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
    static OCCUPANTS: RefCell<Option<Occupants>> = const { RefCell::new(None) };
}

struct Occupants {
    poses: HashMap<String, OccupantPose>,
    seeded: bool,
    last_time: f32,
    step_accum: f32,
}

struct OccupantPose {
    x0: i32,
    floor_offset: i32,
    frame: usize,
    facing_back: bool,
    rng: u64,
}

impl OccupantPose {
    fn next(&mut self) -> u32 {
        let mut x = self.rng.max(1);
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.rng = x;
        (x >> 32) as u32
    }

    fn below(&mut self, n: u32) -> u32 {
        if n == 0 {
            0
        } else {
            self.next() % n
        }
    }
}

fn with_layout<R, F: FnOnce(&HouseLayout) -> R>(data: &Data, f: F) -> R {
    LAYOUT.with(|cell| {
        let mut slot = cell.borrow_mut();
        let layout = slot.get_or_insert_with(|| load_layout(data));
        f(layout)
    })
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

fn label_seed(label: &str) -> u64 {
    let mut h = 1469598103934665603u64;
    for byte in label.bytes() {
        h ^= byte as u64;
        h = h.wrapping_mul(1099511628211);
    }
    h.max(1)
}

fn occupant_art<'a>(data: &'a Data, number: i32) -> Option<&'a [String]> {
    let id = if number <= 10 {
        "mushroom_baby"
    } else {
        "fairy_baby"
    };
    let opponent = data.opponent(id)?;
    Some(
        opponent
            .variants
            .get("primary")
            .map(|s| s.art.as_slice())
            .unwrap_or(opponent.art.as_slice()),
    )
}

fn home_window_bounds(house: &Sprite) -> Option<(i32, i32)> {
    let windows = window_rects(&house.mask);
    let first = windows.first()?;
    let last = windows.last()?;
    Some((first.0, last.1))
}

fn house_row_spans(art: &[String]) -> Vec<Option<(i32, i32)>> {
    art.iter()
        .map(|row| {
            let filled: Vec<i32> = row
                .chars()
                .enumerate()
                .filter(|(_, ch)| *ch != ' ')
                .map(|(idx, _)| idx as i32)
                .collect();
            filled.first().copied().zip(filled.last().copied())
        })
        .collect()
}

fn can_place(house: &Sprite, occ_art: &[String], x0: i32, floor_offset: i32) -> bool {
    let spans = house_row_spans(&house.art);
    let occ_h = occ_art.len() as i32;
    let y0 = (house.art.len() as i32 - occ_h - floor_offset).max(0);
    for (ly, row) in occ_art.iter().enumerate() {
        let house_y = y0 + ly as i32;
        let Some(Some((min_x, max_x))) = spans.get(house_y as usize) else {
            return false;
        };
        for (lx, ch) in row.chars().enumerate() {
            if ch == ' ' {
                continue;
            }
            let house_x = x0 + lx as i32;
            if house_x < *min_x || house_x > *max_x {
                return false;
            }
        }
    }
    true
}

fn init_pose(data: &Data, label: &str, number: i32) -> OccupantPose {
    let mut x0 = 0;
    let floor_offset = 1;
    if let (Some(house), Some(occ_art)) = (data.obj("house_02"), occupant_art(data, number)) {
        if let Some((min_x, max_x)) = home_window_bounds(house) {
            let occ_w = occ_art.iter().map(|r| r.chars().count()).max().unwrap_or(0) as i32;
            x0 = (min_x + max_x) / 2 - occ_w / 2;
            if let Some((all_min, all_max)) = home_window_bounds(house) {
                x0 = x0.clamp(all_min - occ_w + 1, all_max);
            }
            let occ_h = occ_art.len() as i32;
            let _ = occ_h;
        }
    }
    OccupantPose {
        x0,
        floor_offset,
        frame: 0,
        facing_back: false,
        rng: label_seed(label),
    }
}

fn init_occupants(data: &Data) -> Occupants {
    let mut poses = HashMap::new();
    for spec in house_specs() {
        poses.insert(
            spec.label.clone(),
            init_pose(data, &spec.label, spec.number),
        );
    }
    Occupants {
        poses,
        seeded: false,
        last_time: 0.0,
        step_accum: 0.0,
    }
}

fn step_occupants(data: &Data, occupants: &mut Occupants) {
    let Some(house) = data.obj("house_02") else {
        return;
    };
    for spec in house_specs() {
        let Some(occ_art) = occupant_art(data, spec.number) else {
            continue;
        };
        let Some((min_x, max_x)) = home_window_bounds(house) else {
            continue;
        };
        let occ_w = occ_art.iter().map(|r| r.chars().count()).max().unwrap_or(0) as i32;
        let occ_h = occ_art.len() as i32;
        let Some(pose) = occupants.poses.get_mut(&spec.label) else {
            continue;
        };
        if pose.below(2) == 0 {
            continue;
        }
        let direction = pose.below(4);
        let distance = 1 + pose.below(2) as i32; // 1 or 2 steps, like Python
        let mut x0 = pose.x0;
        let mut floor_offset = pose.floor_offset;
        match direction {
            0 => x0 -= distance,
            1 => x0 += distance,
            2 => floor_offset += distance,
            _ => floor_offset -= distance,
        }
        x0 = x0.clamp(min_x - occ_w + 1, max_x);
        floor_offset = floor_offset.clamp(1, 3);
        if can_place(house, occ_art, x0, floor_offset) {
            pose.x0 = x0;
            pose.floor_offset = floor_offset;
            pose.frame = (pose.frame + 1) % 3;
            if direction == 2 {
                pose.facing_back = true;
            } else if direction == 3 {
                pose.facing_back = false;
            }
        }
        let _ = occ_h;
    }
}

pub fn update(data: &Data, ctx: &FrameContext) {
    OCCUPANTS.with(|cell| {
        let mut slot = cell.borrow_mut();
        let occupants = slot.get_or_insert_with(|| init_occupants(data));
        if !occupants.seeded {
            let warmup = std::env::var("LOKARTA_ACTOR_WARMUP")
                .ok()
                .and_then(|v| v.trim().parse::<f32>().ok())
                .unwrap_or(0.0);
            for _ in 0..warmup.max(0.0).floor() as usize {
                step_occupants(data, occupants);
            }
            occupants.seeded = true;
            occupants.last_time = ctx.time;
        }
        if !ctx.frozen {
            let dt = (ctx.time - occupants.last_time).clamp(0.0, 0.1);
            occupants.last_time = ctx.time;
            occupants.step_accum += dt;
            // One pose update per second, matching the Python motion clock.
            while occupants.step_accum >= 1.0 {
                occupants.step_accum -= 1.0;
                step_occupants(data, occupants);
            }
        }
    });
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

pub fn collect(ctx: &FrameContext, data: &Data, backside: bool) -> Vec<crate::props::Item> {
    let height = data
        .obj("house_02")
        .or_else(|| data.obj("house"))
        .map(|house| house.art.len() as i32)
        .unwrap_or(14);
    with_layout(data, |layout| collect_inner(ctx, layout, backside, height))
}

fn collect_inner(
    ctx: &FrameContext,
    layout: &HouseLayout,
    backside: bool,
    height: i32,
) -> Vec<crate::props::Item> {
    use crate::props::{Item, Kind};
    let hidden = depth::hidden_ground_rows(ctx.row);
    let ground_top = ctx.horizon;
    let specs = house_specs();
    let mut items = Vec::new();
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
        items.push(Item {
            x: sx,
            y: top,
            base_y: y_base,
            depth: spec.depth,
            z_bias: 0,
            kind: Kind::House {
                number: spec.number,
                label: spec.label,
            },
        });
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
        // Interhouse trees live in the house pass in travel_v01, which adds
        // the same +1 baseline offset as the facades.
        let top = y_base - (tree.height - 1) + 1;
        if sx + tree.width <= 0 || sx >= SCREEN_W || top + tree.height <= 0 || top >= SCREEN_H {
            continue;
        }
        items.push(Item {
            x: sx,
            y: top,
            base_y: y_base,
            depth: tree.depth,
            z_bias: 0,
            kind: Kind::Tree {
                object_id: tree.object_id.clone(),
            },
        });
    }
    items
}

pub fn draw_house_item(
    canvas: &mut Canvas,
    data: &Data,
    ctx: &FrameContext,
    number: i32,
    label: &str,
    sx: i32,
    top: i32,
) {
    let Some(house) = data.obj("house_02").or_else(|| data.obj("house")) else {
        return;
    };
    let height = house.art.len() as i32;
    with_layout(data, |layout| {
        draw_facade(canvas, data, house, sx, top, number, label, ctx, layout);
    });
    let lx = sx + (HOUSE_WIDTH - label.chars().count() as i32) / 2 - 1;
    let ly = top + ((height - 1).min(5) - 3) + 1;
    if ly >= 0 && ly < SCREEN_H && lx + label.chars().count() as i32 > 0 && lx < SCREEN_W {
        canvas.fill(lx, ly, label.chars().count() as i32, 1, ' ', WHITE);
        canvas.text(lx, ly, label, WHITE);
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
    label: &str,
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
        label,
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
    label: &str,
    variant: Option<&HouseVariant>,
    _ctx: &FrameContext,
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

    let (occ_x0, floor_offset, facing_back, frame_index) = OCCUPANTS.with(|cell| {
        let mut slot = cell.borrow_mut();
        let occupants = slot.get_or_insert_with(|| init_occupants(data));
        occupants
            .poses
            .get(label)
            .map(|pose| (pose.x0, pose.floor_offset, pose.facing_back, pose.frame))
            .unwrap_or_else(|| {
                let pose = init_pose(data, label, number);
                (pose.x0, pose.floor_offset, pose.facing_back, pose.frame)
            })
    });

    let base_art = opponent
        .variants
        .get("primary")
        .map(|s| (&s.art, &s.mask))
        .unwrap_or((&opponent.art, &opponent.mask));
    let occ_h = base_art.0.len() as i32;
    if occ_h == 0 {
        return;
    }

    let frame = if facing_back && mushroom {
        match frame_index {
            0 => "back_a",
            1 => "back_b",
            _ => "back_primary",
        }
    } else {
        match frame_index {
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
    fn occupants_step_one_or_two_cells_and_stay_in_bounds() {
        let data = Data::load().expect("assets");
        let house = data.obj("house_02").expect("house_02");
        let mut occupants = init_occupants(&data);
        for _ in 0..12 {
            let before: Vec<(i32, i32)> = house_specs()
                .iter()
                .filter_map(|spec| occupants.poses.get(&spec.label))
                .map(|pose| (pose.x0, pose.floor_offset))
                .collect();
            step_occupants(&data, &mut occupants);
            for (idx, spec) in house_specs().iter().enumerate() {
                let pose = occupants.poses.get(&spec.label).expect("pose");
                let (bx, by) = before[idx];
                assert!((pose.x0 - bx).abs() <= 2, "x step is one or two cells");
                assert!((pose.floor_offset - by).abs() <= 2);
                let art = occupant_art(&data, spec.number).expect("occupant art");
                assert!(
                    can_place(house, art, pose.x0, pose.floor_offset),
                    "occupant stays inside the house"
                );
            }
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
