//! Depth-aware ground, road, and crossroad geometry.
//!
//! Ported from `cottage_v04.py` / `travel_v01.py`. The ground is a dense field
//! of grass tufts and scatter; the road is a centered trapezoid that widens
//! with distance from the horizon, and every 30 world rows a crossroad band
//! cuts across the whole width.

use crate::canvas::Canvas;
use crate::data::Data;
use crate::depth;
use crate::frame::FrameContext;
use crate::world::{SCREEN_H, SCREEN_W};

pub const ROAD_BASE_WIDTH: i32 = 7;
pub const ROAD_EXPAND_ROWS: i32 = 15;
pub const CROSSROAD_INTERVAL_ROWS: i32 = 30;
pub const CROSSROAD_DIRT_ROWS: i32 = 5;

const ROAD_COLOR: (u8, u8, u8) = (170, 170, 170);
const STONE_COLORS: [(u8, u8, u8); 2] = [(185, 185, 185), (140, 140, 140)];
const PEBBLE_COLORS: [(u8, u8, u8); 6] = [
    (97, 102, 68),
    (71, 74, 51),
    (143, 161, 147),
    (115, 134, 120),
    (245, 245, 255),
    (230, 230, 250),
];
const FLOWER_COLORS: [(u8, u8, u8); 3] = [(232, 200, 96), (232, 140, 160), (190, 160, 232)];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Crossroad {
    Stone,
    Dirt,
}

/// Road width for a row `distance` below the horizon. Widens for the first 15
/// rows, then holds.
pub fn road_width_for_horizon_distance(distance: i32) -> i32 {
    let distance = distance.max(0);
    let perspective_row = distance.min(ROAD_EXPAND_ROWS - 1);
    let expand_steps = perspective_row / 2;
    SCREEN_W.min(ROAD_BASE_WIDTH + expand_steps * 2)
}

/// Screen-space road bounds for one row.
fn road_geometry(distance: i32, center: i32) -> (i32, i32) {
    let width = road_width_for_horizon_distance(distance);
    let half = width / 2;
    let start = center - half;
    let end = start + width - 1;
    (start, end)
}

pub fn crossroad_row_phase(world_row: i32) -> Option<Crossroad> {
    if world_row < CROSSROAD_INTERVAL_ROWS {
        return None;
    }
    let offset = world_row % CROSSROAD_INTERVAL_ROWS;
    if offset == 0 || offset == CROSSROAD_DIRT_ROWS + 1 {
        Some(Crossroad::Stone)
    } else if (1..=CROSSROAD_DIRT_ROWS).contains(&offset) {
        Some(Crossroad::Dirt)
    } else {
        None
    }
}

/// Draw ground from the horizon to the bottom row. The HUD covers rows 27–29
/// opaquely when it is enabled, so a terrain-only capture is not left blank.
pub fn draw(canvas: &mut Canvas, data: &Data, ctx: &FrameContext) {
    let horizon = ctx.horizon.clamp(0, SCREEN_H - 1);
    let last = (SCREEN_H - 1).max(horizon);
    let window_start = depth::window_start(ctx.row);
    for y in horizon..=last {
        let distance = y - horizon;
        let world_row = window_start + distance;
        match crossroad_row_phase(world_row) {
            Some(phase) => draw_crossroad_row(canvas, y, distance, world_row, ctx, phase),
            None => draw_ground_row(canvas, y, distance, world_row, data, ctx),
        }
    }
}

fn draw_ground_row(
    canvas: &mut Canvas,
    y: i32,
    distance: i32,
    world_row: i32,
    data: &Data,
    ctx: &FrameContext,
) {
    let (start, end) = road_geometry(distance, ctx.road_center_screen);
    let push_left = (end - start + 1) / 2;
    let push_right = (end - start + 1) - push_left;

    for x in 0..SCREEN_W {
        let (ch, color) = if x < start {
            // Ground is pushed outward around the path rather than squashed.
            let clear_edge = (x - start).abs() <= 2;
            ground_cell(data, x + push_left + ctx.camera_x, world_row, clear_edge)
        } else if x > end {
            let clear_edge = (x - end).abs() <= 2;
            ground_cell(data, x - push_right + ctx.camera_x, world_row, clear_edge)
        } else {
            road_cell(x + ctx.camera_x, world_row)
        };
        canvas.put(x, y, ch, color);
    }

    // Stone edging on the non-crossroad path.
    let mut edge = |x: i32| {
        if (0..SCREEN_W).contains(&x) {
            let h = hash(x + ctx.camera_x, world_row ^ 0x5bd1_e995);
            let ch = if h & 1 == 0 { 'o' } else { 'O' };
            canvas.put(x, y, ch, STONE_COLORS[(h as usize >> 1) % 2]);
        }
    };
    edge(start - 1);
    edge(end + 1);
}

fn draw_crossroad_row(
    canvas: &mut Canvas,
    y: i32,
    distance: i32,
    world_row: i32,
    ctx: &FrameContext,
    phase: Crossroad,
) {
    // A crossroad paints the whole screen width, so it reads as a band.
    for x in 0..SCREEN_W {
        let h = hash(x + ctx.camera_x, world_row ^ 0x27d4_eb2d);
        let (ch, color) = match phase {
            Crossroad::Stone => {
                let ch = if h & 1 == 0 { 'o' } else { 'O' };
                (ch, STONE_COLORS[(h as usize >> 1) % 2])
            }
            Crossroad::Dirt => (road_char(h), ROAD_COLOR),
        };
        canvas.put(x, y, ch, color);
    }

    // Keep the path readable through the band.
    let (start, end) = road_geometry(distance, ctx.road_center_screen);
    for x in start.max(0)..=end.min(SCREEN_W - 1) {
        let h = hash(x + ctx.camera_x, world_row ^ 0x1656_67b1);
        canvas.put(x, y, road_char(h), ROAD_COLOR);
    }
}

fn road_cell(world_x: i32, world_row: i32) -> (char, (u8, u8, u8)) {
    let h = hash(world_x, world_row ^ 0x3c6e_f35f);
    (road_char(h), ROAD_COLOR)
}

fn road_char(h: u32) -> char {
    const ROAD_CHARS: [char; 4] = ['.', ',', '\'', '`'];
    ROAD_CHARS[(h as usize >> 3) % ROAD_CHARS.len()]
}

/// One ground cell: mostly grass from `objects.json`'s `grass` art/mask, with
/// sparse pebbles and flowers. Cells beside the road stay clean so the path
/// edge reads as a deliberate line rather than a noisy fringe.
fn ground_cell(
    data: &Data,
    world_x: i32,
    world_row: i32,
    clear_edge: bool,
) -> (char, (u8, u8, u8)) {
    if clear_edge {
        return grass_cell(data, world_x);
    }
    let h = hash(world_x, world_row);
    match h % 160 {
        0..=1 => {
            let glyph = if h & 8 == 0 { 'o' } else { 'O' };
            (
                glyph,
                PEBBLE_COLORS[(h as usize >> 4) % PEBBLE_COLORS.len()],
            )
        }
        2 => {
            let glyph = if h & 8 == 0 { '*' } else { '\'' };
            (
                glyph,
                FLOWER_COLORS[(h as usize >> 4) % FLOWER_COLORS.len()],
            )
        }
        _ => grass_cell(data, world_x),
    }
}

fn grass_cell(data: &Data, world_x: i32) -> (char, (u8, u8, u8)) {
    let (art, mask) = data
        .obj("grass")
        .map(|g| (g.art.first(), g.mask.first()))
        .unwrap_or((None, None));
    let art = art.map(String::as_str).unwrap_or("~");
    let mask = mask.map(String::as_str).unwrap_or("g");
    let a: Vec<char> = art.chars().collect();
    let m: Vec<char> = mask.chars().collect();
    let idx = world_x.rem_euclid(a.len().max(1) as i32) as usize;
    let ch = a.get(idx).copied().unwrap_or('~');
    let color = m
        .get(idx)
        .and_then(|k| data.colors.get(k).copied())
        .unwrap_or((56, 120, 56));
    (ch, color)
}

fn hash(x: i32, y: i32) -> u32 {
    let mut h = (x as u32).wrapping_mul(374_761_393) ^ (y as u32).wrapping_mul(668_265_263);
    h ^= h >> 13;
    h = h.wrapping_mul(1_274_126_177);
    h ^ (h >> 16)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn road_widens_then_holds() {
        assert_eq!(road_width_for_horizon_distance(0), 7);
        assert_eq!(road_width_for_horizon_distance(1), 7);
        assert_eq!(road_width_for_horizon_distance(2), 9);
        assert_eq!(road_width_for_horizon_distance(4), 11);
        assert_eq!(road_width_for_horizon_distance(14), 21);
        assert_eq!(road_width_for_horizon_distance(60), 21);
        assert!(road_width_for_horizon_distance(3) > road_width_for_horizon_distance(1));
    }

    #[test]
    fn crossroad_band_matches_cottage_v04() {
        assert_eq!(crossroad_row_phase(29), None);
        assert_eq!(crossroad_row_phase(30), Some(Crossroad::Stone));
        assert_eq!(crossroad_row_phase(31), Some(Crossroad::Dirt));
        assert_eq!(crossroad_row_phase(35), Some(Crossroad::Dirt));
        assert_eq!(crossroad_row_phase(36), Some(Crossroad::Stone));
        assert_eq!(crossroad_row_phase(37), None);
        assert_eq!(crossroad_row_phase(60), Some(Crossroad::Stone));
    }
}
