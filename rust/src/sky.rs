//! Wide, drifting cloud field.
//!
//! Ported from `travel_v01.py` / `cottage_v04.py`: a 124-row sky layer of
//! `cloud_*` objects scattered across a field several screens wide. The field
//! is anchored to the sky bottom and clipped to `FrameContext::sky_rows`, so
//! walking into depth reveals less sky.

use std::cell::RefCell;

use crate::canvas::Canvas;
use crate::data::Data;
use crate::depth;
use crate::frame::FrameContext;
use crate::world::{SCREEN_W, WORLD_W};

pub const SKY_LAYER_HEIGHT: i32 = 124;
pub const SKY_LAYER_BASE_BOTTOM: i32 = 24;
/// Match `travel_v01.spawn_clouds_wide`: the cloud field spans the whole
/// avenue, not just the viewport, so density matches the Python reference.
pub const SKY_FIELD_W: i32 = WORLD_W;
/// Fixed seed so captures start from the same cloud layout.
const CLOUD_SEED: u64 = 14_113;
const TICK: f32 = 0.033;

const CLOUD_PALETTE: [(u8, u8, u8); 5] = [
    (255, 255, 255),
    (236, 240, 246),
    (214, 222, 235),
    (198, 216, 246),
    (178, 204, 242),
];

#[derive(Clone, Copy, PartialEq, Eq)]
enum Size {
    Small,
    Medium,
    Large,
}

impl Size {
    fn from_id(id: &str) -> Size {
        if id.contains("_large_") {
            Size::Large
        } else if id.contains("_medium_") {
            Size::Medium
        } else {
            Size::Small
        }
    }

    fn weight(self) -> f32 {
        match self {
            Size::Large => 0.72,
            Size::Medium => 1.0,
            Size::Small => 1.28,
        }
    }
}

struct Template {
    id: String,
    width: i32,
    height: i32,
    size: Size,
    art: Vec<String>,
}

pub struct Cloud {
    x: f32,
    y: i32,
    speed: f32,
    template: usize,
}

pub struct Sky {
    clouds: Vec<Cloud>,
    templates: Vec<Template>,
    #[allow(dead_code)]
    seed: u64,
    time: f32,
}

thread_local! {
    static FIELD: RefCell<Option<Sky>> = const { RefCell::new(None) };
}

/// Draw (and advance) the shared cloud field. Kept as a free helper so
/// `scene` needs no mutable scene state beyond `FrameContext`.
pub fn draw(canvas: &mut Canvas, data: &Data, ctx: &FrameContext) {
    FIELD.with(|cell| {
        let mut slot = cell.borrow_mut();
        let sky = slot.get_or_insert_with(|| Sky::new(data));
        if !ctx.frozen {
            sky.update(TICK);
        }
        sky.draw(canvas, data, ctx);
    });
}

impl Sky {
    pub fn new(data: &Data) -> Sky {
        let mut ids: Vec<&String> = data
            .objects
            .keys()
            .filter(|k| k.starts_with("cloud_"))
            .collect();
        // HashMap order is not stable; sort so the seeded layout is stable.
        ids.sort();
        let templates: Vec<Template> = ids
            .iter()
            .filter_map(|id| {
                let sprite = data.obj(id)?;
                Some(Template {
                    id: (*id).clone(),
                    width: sprite
                        .art
                        .iter()
                        .map(|l| l.chars().count())
                        .max()
                        .unwrap_or(1) as i32,
                    height: sprite.art.len() as i32,
                    size: Size::from_id(id),
                    art: sprite.art.clone(),
                })
            })
            .collect();

        let clouds = if parity_mode() {
            load_parity_clouds(data, &templates).unwrap_or_else(|| spawn_clouds(&templates))
        } else {
            spawn_clouds(&templates)
        };

        Sky {
            clouds,
            templates,
            seed: CLOUD_SEED,
            time: 0.0,
        }
    }

    pub fn update(&mut self, dt: f32) {
        self.time += dt.max(0.0);
    }

    pub fn draw(&self, canvas: &mut Canvas, _data: &Data, ctx: &FrameContext) {
        let bottom = sky_bottom_anchor(ctx.row);
        let top = bottom - (SKY_LAYER_HEIGHT - 1);
        // The scene clock is authoritative; the internal accumulator keeps the
        // field moving when a caller drives `Sky` directly (tests, captures).
        // Frozen captures pin the field so Python/Rust layouts are comparable.
        let time = if ctx.frozen {
            0.0
        } else {
            self.time.max(ctx.time)
        };
        for cloud in &self.clouds {
            let Some(t) = self.templates.get(cloud.template) else {
                continue;
            };
            let width = t.width.max(1) as f32;
            // Match `travel_v01`: cloud.x is the world-space left edge. Drift it
            // in world space, wrap it once it has fully passed the left edge,
            // and only then subtract the camera.
            let mut field_x = cloud.x - cloud.speed * time;
            while field_x + width < 0.0 {
                field_x = SKY_FIELD_W as f32 + field_x + width;
            }
            // Python uses int(cloud_x) - camera_x, i.e. truncation toward zero.
            let x0 = (field_x - ctx.camera_x as f32) as i32;
            for (dy, row) in t.art.iter().enumerate() {
                let y = top + cloud.y + dy as i32;
                if y < 0 || y >= ctx.sky_rows {
                    continue;
                }
                for (dx, ch) in row.chars().enumerate() {
                    if ch == ' ' {
                        continue;
                    }
                    let sx = x0 + dx as i32;
                    if !(0..SCREEN_W).contains(&sx) {
                        continue;
                    }
                    canvas.put(sx, y, ch, cloud_color(&t.id, dy, dx));
                }
            }
        }
    }
}

fn parity_mode() -> bool {
    ["LOKARTA_PARITY", "LOKARTA_CLOUD_FIXTURE"]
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

/// Deterministic Rust-side cloud field used for normal gameplay.
fn spawn_clouds(templates: &[Template]) -> Vec<Cloud> {
    let count = (((SKY_FIELD_W * SKY_LAYER_HEIGHT) as f32) / 240.0)
        .round()
        .clamp(20.0, 96.0) as usize;
    let mut rng = Rng::new(CLOUD_SEED);
    let mut clouds = Vec::with_capacity(count);
    if templates.is_empty() {
        return clouds;
    }
    for _ in 0..count {
        let template = rng.below(templates.len() as u32) as usize;
        let t = &templates[template];
        let y_max = (SKY_LAYER_HEIGHT - t.height).max(0);
        let y = if y_max > 0 {
            rng.below((y_max + 1) as u32) as i32
        } else {
            0
        };
        let x_min = -(t.width.max(1) / 2);
        let span = (SKY_FIELD_W - x_min).max(1) as u32;
        let x = (x_min + rng.below(span) as i32) as f32;
        let speed = cloud_speed(t.size, y, &mut rng);
        clouds.push(Cloud {
            x,
            y,
            speed,
            template,
        });
    }
    clouds
}

/// Load the Python-generated cloud layout used by parity captures. The cloud
/// field is generative, but this keeps the two builds' sky spans identical.
fn load_parity_clouds(data: &Data, templates: &[Template]) -> Option<Vec<Cloud>> {
    let path = data
        .root
        .join("docs")
        .join("data")
        .join("cloud_layout.json");
    let text = std::fs::read_to_string(path).ok()?;
    let value: serde_json::Value = serde_json::from_str(&text).ok()?;
    let items = value.get("clouds")?.as_array()?;
    let mut clouds = Vec::with_capacity(items.len());
    for item in items {
        let id = item.get("id")?.as_str()?;
        let template = templates.iter().position(|t| t.id == id)?;
        clouds.push(Cloud {
            x: item.get("x")?.as_f64()? as f32,
            y: item.get("y")?.as_f64()? as i32,
            speed: item.get("speed")?.as_f64()? as f32,
            template,
        });
    }
    Some(clouds)
}

/// Bottom of the sky layer in screen space; rises as the ground rises.
pub fn sky_bottom_anchor(row: i32) -> i32 {
    let ground_rise = (depth::visible_total(row) - depth::STEP).max(0);
    (SKY_LAYER_BASE_BOTTOM + ground_rise / 2).clamp(0, SKY_LAYER_HEIGHT - 1)
}

fn cloud_speed(size: Size, y: i32, rng: &mut Rng) -> f32 {
    let y_norm = (y as f32 / (SKY_LAYER_HEIGHT - 1) as f32).clamp(0.0, 1.0);
    let height_weight = 0.72 + (0.62 * y_norm);
    let variance = 1.0 + (rng.next_f32() * 3.0);
    0.25 * size.weight() * height_weight * variance
}

/// Stable per-cell cloud shade, mirroring `cloud_color_code` in `battle_scene`.
fn cloud_color(id: &str, row: usize, col: usize) -> (u8, u8, u8) {
    let mut seed: u32 = 2_166_136_261;
    for byte in format!("{}:{}:{}:l", id, row, col).bytes() {
        seed ^= byte as u32;
        seed = seed.wrapping_mul(16_777_619);
    }
    CLOUD_PALETTE[(seed as usize) % CLOUD_PALETTE.len()]
}

/// Tiny deterministic xorshift, so sky layout never depends on wall time.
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

    fn next_f32(&mut self) -> f32 {
        self.next_u32() as f32 / u32::MAX as f32
    }

    fn below(&mut self, n: u32) -> u32 {
        if n == 0 {
            0
        } else {
            self.next_u32() % n
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cloud_field_is_seeded_and_sized() {
        let data = Data::load().expect("assets");
        let a = Sky::new(&data);
        let b = Sky::new(&data);
        assert_eq!(a.clouds.len(), 96);
        assert_eq!(a.clouds.len(), b.clouds.len());
        for (ca, cb) in a.clouds.iter().zip(b.clouds.iter()) {
            assert_eq!(ca.x, cb.x);
            assert_eq!(ca.y, cb.y);
            assert_eq!(ca.speed, cb.speed);
            assert!(ca.y >= 0 && ca.y < SKY_LAYER_HEIGHT);
        }
    }

    #[test]
    fn sky_anchor_rises_with_depth() {
        assert!(sky_bottom_anchor(200) > sky_bottom_anchor(15));
        assert!(sky_bottom_anchor(15) > sky_bottom_anchor(5));
        assert_eq!(sky_bottom_anchor(5), 24);
        assert_eq!(sky_bottom_anchor(15), 29);
        assert!(sky_bottom_anchor(200) < SKY_LAYER_HEIGHT);
    }

    #[test]
    fn update_accumulates_time() {
        let data = Data::load().expect("assets");
        let mut sky = Sky::new(&data);
        assert_eq!(sky.time, 0.0);
        sky.update(0.5);
        sky.update(-1.0);
        assert!((sky.time - 0.5).abs() < 1e-6);
    }
}
