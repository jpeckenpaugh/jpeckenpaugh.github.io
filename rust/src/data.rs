//! Content loading.
//!
//! The Python game ships art, stats, items, quests, and world triggers as JSON.
//! A port should not re-invent them, so this module reads the same files.
//!
//! Two data directories exist: `docs/data` is the current source for quests and
//! items, while `legacy/data` still holds the richer art (avatar facing sets,
//! mushroom art variations). We read `docs/data` first and fill any missing
//! fields from `legacy/data`, so neither has to be copied by hand.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use serde_json::Value;

use crate::canvas::hex;

#[derive(Clone)]
pub struct Sprite {
    pub art: Vec<String>,
    pub mask: Vec<String>,
}

#[derive(Clone)]
pub struct Opponent {
    pub name: String,
    pub level: i32,
    pub hp: i32,
    pub atk: i32,
    pub defense: i32,
    pub arrival: String,
    pub art: Vec<String>,
    pub mask: Vec<String>,
    /// `art_variations` labels (primary/a/b/back_*), used for the street walk.
    pub variants: HashMap<String, Sprite>,
}

#[derive(Clone)]
pub struct Avatar {
    pub base: Sprite,
    pub names: Vec<String>,
    /// facing -> pose (`idle`, `step_a`, `step_b`) -> sprite
    pub facings: HashMap<String, HashMap<String, Sprite>>,
}

impl Avatar {
    /// Pick a frame for a facing and step (0 idle, 1 step_a, 2 step_b).
    pub fn pose(&self, facing: &str, step: u8) -> &Sprite {
        let poses = self
            .facings
            .get(facing)
            .or_else(|| self.facings.get("front"));
        let pose = match step {
            1 => "step_a",
            2 => "step_b",
            _ => "idle",
        };
        poses
            .and_then(|p| p.get(pose))
            .or_else(|| poses.and_then(|p| p.get("idle")))
            .unwrap_or(&self.base)
    }
}

#[derive(Clone)]
pub struct ItemDef {
    pub id: String,
    pub name: String,
    pub kind: String,
    pub hp: i32,
    pub mp: i32,
    pub atk: i32,
    pub defense: i32,
    pub price: i32,
    pub desc: String,
}

#[derive(Clone)]
pub struct Quest {
    pub title: String,
    pub dialog: Vec<String>,
    pub summary_active: String,
    pub summary_complete: String,
    pub opponent: String,
    pub count: usize,
    pub reward_gp: i32,
    pub reward_xp: i32,
}

/// A world interaction. Both axes matter: the same x on another avenue must not
/// open the same door.
#[derive(Clone)]
pub struct Trigger {
    /// Stable identifier for future quest/script wiring.
    #[allow(dead_code)]
    pub id: String,
    pub kind: String,
    pub x: i32,
    pub row: i32,
    pub x_radius: i32,
    pub row_radius: i32,
    pub prompt: String,
    /// Optional place label appended to the inline prompt (`#10 Ave A`).
    pub address: Option<String>,
    pub quest: Option<String>,
}

pub struct Data {
    pub root: PathBuf,
    pub objects: HashMap<String, Sprite>,
    pub colors: HashMap<char, (u8, u8, u8)>,
    pub opponents: HashMap<String, Opponent>,
    pub avatars: HashMap<String, Avatar>,
    pub items: HashMap<String, ItemDef>,
    pub quests: HashMap<String, Quest>,
    pub triggers: Vec<Trigger>,
}

fn strings(v: &Value) -> Vec<String> {
    v.as_array()
        .map(|a| {
            a.iter()
                .map(|s| s.as_str().unwrap_or("").to_string())
                .collect()
        })
        .unwrap_or_default()
}

fn sprite(v: &Value) -> Sprite {
    // Current docs use `color_map`; a few legacy props use `color_mask`.
    let mask = if v.get("color_map").is_some() {
        strings(&v["color_map"])
    } else {
        strings(&v["color_mask"])
    };
    Sprite {
        art: strings(&v["art"]),
        mask,
    }
}

/// Fill keys missing from `dst` with values from `src` (one level deep). This
/// is what lets `docs/data` stay authoritative while `legacy/data` supplies the
/// avatar facing sets and mushroom variants it lacks.
fn merge_missing(dst: &mut Value, src: &Value) {
    let (Some(dst_obj), Some(src_obj)) = (dst.as_object_mut(), src.as_object()) else {
        return;
    };
    for (k, v) in src_obj {
        if !dst_obj.contains_key(k) {
            dst_obj.insert(k.clone(), v.clone());
        }
    }
}

fn merge_top_map(dst: &mut Value, src: &Value) {
    let (Some(dst_obj), Some(src_obj)) = (dst.as_object_mut(), src.as_object()) else {
        return;
    };
    for (id, legacy) in src_obj {
        match dst_obj.get_mut(id) {
            Some(current) => merge_missing(current, legacy),
            None => {
                dst_obj.insert(id.clone(), legacy.clone());
            }
        }
    }
}

fn find_data_dirs() -> Result<(PathBuf, PathBuf, Option<PathBuf>), String> {
    let cwd = std::env::current_dir().map_err(|e| e.to_string())?;
    let mut dir = cwd.clone();
    let mut docs = None;
    let mut legacy = None;
    for _ in 0..6 {
        let d = dir.join("docs").join("data");
        if docs.is_none() && d.join("objects.json").exists() {
            docs = Some(d);
        }
        let l = dir.join("legacy").join("data");
        if legacy.is_none() && l.join("objects.json").exists() {
            legacy = Some(l);
        }
        if docs.is_some() {
            break;
        }
        match dir.parent() {
            Some(p) => dir = p.to_path_buf(),
            None => break,
        }
    }
    match (docs, legacy) {
        (Some(docs), legacy) => Ok((cwd, docs, legacy)),
        (None, Some(legacy)) => Ok((cwd, legacy.clone(), None)),
        (None, None) => Err(format!(
            "could not find docs/data or legacy/data above {}\nrun from rust/ or the repo root",
            cwd.display()
        )),
    }
}

fn read_json(dir: &Path, name: &str) -> Result<Value, String> {
    let p = dir.join(name);
    let text = std::fs::read_to_string(&p).map_err(|e| format!("read {}: {}", p.display(), e))?;
    serde_json::from_str(&text).map_err(|e| format!("parse {}: {}", p.display(), e))
}

impl Data {
    pub fn load() -> Result<Data, String> {
        let (cwd, primary, fallback) = find_data_dirs()?;
        // The repo root is the directory that contains the data parent.
        let root = primary
            .parent()
            .and_then(|p| p.parent())
            .map(|p| p.to_path_buf())
            .unwrap_or(cwd);

        let read = |f: &str| -> Result<Value, String> { read_json(&primary, f) };
        let read_fallback =
            |f: &str| -> Option<Value> { fallback.as_ref().and_then(|d| read_json(d, f).ok()) };

        let objects_json = read("objects.json")?;
        let mut objects = HashMap::new();
        // `travel_v01` reads the rich legacy art for objects; docs only has a
        // simplified tree set. Prefer legacy art and fill any docs-only ids.
        if let Some(legacy) = read_fallback("objects.json") {
            if let Some(map) = legacy.as_object() {
                for (k, v) in map {
                    if v.get("art").is_some() {
                        objects.insert(k.clone(), sprite(v));
                    }
                }
            }
        }
        if let Some(map) = objects_json.as_object() {
            for (k, v) in map {
                if !objects.contains_key(k) && v.get("art").is_some() {
                    objects.insert(k.clone(), sprite(v));
                }
            }
        }

        let colors_json = read("colors.json")?;
        let mut colors = HashMap::new();
        if let Some(map) = colors_json.as_object() {
            for (k, v) in map {
                // Palette keys are single characters; skip metadata entries such
                // as `random` so they cannot overwrite a glyph colour.
                if k.chars().count() != 1 {
                    continue;
                }
                let Some(h) = v.get("hex").and_then(|x| x.as_str()) else {
                    continue;
                };
                let ch = k.chars().next().unwrap_or(' ');
                colors.insert(ch, hex(h));
            }
        }

        let mut players_json = read("players.json").unwrap_or(Value::Null);
        if players_json.is_null() {
            if let Some(v) = read_fallback("players.json") {
                players_json = v;
            }
        }
        if let Some(legacy) = read_fallback("players.json") {
            merge_top_map(&mut players_json, &legacy);
        }
        let mut avatars = HashMap::new();
        if let Some(map) = players_json.as_object() {
            for (k, v) in map {
                let base = sprite(v);
                let names = strings(&v["names"]);
                let mut facings: HashMap<String, HashMap<String, Sprite>> = HashMap::new();
                if let Some(sets) = v.get("facing_sets").and_then(|x| x.as_object()) {
                    for (dir, poses) in sets {
                        let mut map = HashMap::new();
                        if let Some(poses) = poses.as_object() {
                            for (pose, pv) in poses {
                                let mut s = sprite(pv);
                                if s.mask.is_empty() {
                                    s.mask = base.mask.clone();
                                }
                                if s.art.is_empty() {
                                    s = base.clone();
                                }
                                map.insert(pose.clone(), s);
                            }
                        }
                        facings.insert(dir.clone(), map);
                    }
                }
                avatars.insert(
                    k.clone(),
                    Avatar {
                        base,
                        names,
                        facings,
                    },
                );
            }
        }

        let mut opp_json = read("opponents.json")?;
        if let Some(legacy) = read_fallback("opponents.json") {
            // Opponents live under `base_opponents`; merge that map, not just the
            // top-level envelope.
            match (
                opp_json.get_mut("base_opponents"),
                legacy.get("base_opponents"),
            ) {
                (Some(dst), Some(src)) => merge_top_map(dst, src),
                _ => merge_missing(&mut opp_json, &legacy),
            }
        }
        let mut opponents = HashMap::new();
        if let Some(map) = opp_json.get("base_opponents").and_then(|v| v.as_object()) {
            for (k, v) in map {
                let mut variants = HashMap::new();
                if let Some(list) = v.get("art_variations").and_then(|x| x.as_array()) {
                    for entry in list {
                        let label = entry.get("label").and_then(|x| x.as_str()).unwrap_or("");
                        if label.is_empty() {
                            continue;
                        }
                        let mut s = sprite(entry);
                        if s.mask.is_empty() {
                            s.mask = strings(&v["color_map"]);
                        }
                        variants.insert(label.to_string(), s);
                    }
                }
                opponents.insert(
                    k.clone(),
                    Opponent {
                        name: v["name"].as_str().unwrap_or(k).to_string(),
                        level: v["level"].as_i64().unwrap_or(1) as i32,
                        hp: v["hp"].as_i64().unwrap_or(10) as i32,
                        atk: v["atk"].as_i64().unwrap_or(5) as i32,
                        defense: v["defense"].as_i64().unwrap_or(5) as i32,
                        arrival: v["arrival"].as_str().unwrap_or("appears").to_string(),
                        art: strings(&v["art"]),
                        mask: strings(&v["color_map"]),
                        variants,
                    },
                );
            }
        }

        let mut items = HashMap::new();
        if let Ok(json) = read("items.json") {
            if let Some(map) = json.as_object() {
                for (k, v) in map {
                    items.insert(
                        k.clone(),
                        ItemDef {
                            id: k.clone(),
                            name: v["name"].as_str().unwrap_or(k).to_string(),
                            kind: v["type"].as_str().unwrap_or("").to_string(),
                            hp: v["hp"].as_i64().unwrap_or(0) as i32,
                            mp: v["mp"].as_i64().unwrap_or(0) as i32,
                            atk: v["atk"].as_i64().unwrap_or(0) as i32,
                            defense: v["defense"].as_i64().unwrap_or(0) as i32,
                            price: v["price"].as_i64().unwrap_or(0) as i32,
                            desc: v["desc"].as_str().unwrap_or("").to_string(),
                        },
                    );
                }
            }
        }

        let mut quests = HashMap::new();
        if let Ok(json) = read("quests.json") {
            if let Some(map) = json.as_object() {
                for (k, v) in map {
                    // Entries are either a plain string or {"text": "..."}.
                    let dialog: Vec<String> = v["dialog"]
                        .as_array()
                        .map(|a| {
                            a.iter()
                                .filter_map(|e| {
                                    e.as_str().map(|s| s.to_string()).or_else(|| {
                                        e.get("text")
                                            .and_then(|t| t.as_str())
                                            .map(|s| s.to_string())
                                    })
                                })
                                .collect()
                        })
                        .unwrap_or_default();
                    let trial = &v["trial"];
                    let first = trial["opponents"].get(0);
                    let opponent = first
                        .and_then(|o| o.get("opponent_id"))
                        .and_then(|x| x.as_str())
                        .or_else(|| v["art_opponent"].as_str())
                        .unwrap_or("baby_crow")
                        .to_string();
                    let count = first
                        .and_then(|o| o.get("count"))
                        .and_then(|x| x.as_i64())
                        .unwrap_or(1) as usize;
                    quests.insert(
                        k.clone(),
                        Quest {
                            title: v["title"].as_str().unwrap_or(k).to_string(),
                            dialog,
                            summary_active: v["summary_active"]
                                .as_str()
                                .unwrap_or("The quest is underway.")
                                .to_string(),
                            summary_complete: v["summary_complete"]
                                .as_str()
                                .unwrap_or("Quest complete.")
                                .to_string(),
                            opponent,
                            count,
                            reward_gp: 25,
                            reward_xp: 40,
                        },
                    );
                }
            }
        }

        let mut triggers = Vec::new();
        if let Ok(json) = read("overworld.json") {
            if let Some(list) = json.get("triggers").and_then(|x| x.as_array()) {
                for t in list {
                    triggers.push(Trigger {
                        id: t["id"].as_str().unwrap_or("").to_string(),
                        kind: t["kind"].as_str().unwrap_or("").to_string(),
                        x: t["x"].as_i64().unwrap_or(0) as i32,
                        row: t["row"].as_i64().unwrap_or(15) as i32,
                        x_radius: t["x_radius"].as_i64().unwrap_or(16) as i32,
                        row_radius: t["row_radius"].as_i64().unwrap_or(5) as i32,
                        prompt: t["prompt"].as_str().unwrap_or("Use").to_string(),
                        address: t["address"].as_str().map(|s| s.to_string()),
                        quest: t["quest"].as_str().map(|s| s.to_string()),
                    });
                }
            }
        }
        if triggers.is_empty() {
            triggers = default_triggers();
        }

        Ok(Data {
            root,
            objects,
            colors,
            opponents,
            avatars,
            items,
            quests,
            triggers,
        })
    }

    pub fn obj(&self, id: &str) -> Option<&Sprite> {
        self.objects.get(id)
    }

    pub fn opponent(&self, id: &str) -> Option<&Opponent> {
        self.opponents.get(id)
    }

    pub fn avatar(&self, id: &str) -> Option<&Avatar> {
        self.avatars.get(id)
    }

    pub fn item(&self, id: &str) -> Option<&ItemDef> {
        self.items.get(id)
    }

    pub fn quest(&self, id: &str) -> Option<&Quest> {
        self.quests.get(id)
    }

    pub fn save_path(&self) -> PathBuf {
        self.root.join("saves").join("rust-slot1.json")
    }

    /// First trigger whose row and x radii both contain the player.
    pub fn active_trigger(&self, x: i32, row: i32) -> Option<&Trigger> {
        self.triggers
            .iter()
            .find(|t| (x - t.x).abs() <= t.x_radius && (row - t.row).abs() <= t.row_radius)
    }
}

/// Fallback so the slice still runs if `overworld.json` is missing.
fn default_triggers() -> Vec<Trigger> {
    let mk =
        |id: &str, kind: &str, x: i32, row: i32, prompt: &str, address: Option<&str>| Trigger {
            id: id.into(),
            kind: kind.into(),
            x,
            row,
            x_radius: 16,
            row_radius: 5,
            prompt: prompt.into(),
            address: address.map(str::to_string),
            quest: None,
        };
    vec![
        mk("home", "rest", 50, 15, "Rest", None),
        mk("shop", "shop", 58, 55, "Shop", Some("General Store")),
        mk("temple", "temple", 94, 55, "Temple", Some("Temple")),
        mk("mushy_door", "quest", 130, 55, "Knock", Some("#10 Ave A")),
        mk("roaming", "roaming", 210, 75, "Investigate", Some("Ave B")),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn avatars_load_facing_sets() {
        let data = Data::load().expect("assets");
        let avatar = data.avatar("player_01").expect("player_01");
        assert_eq!(avatar.pose("front", 0).art.len(), 10);
        assert!(avatar.facings.contains_key("front"));
        assert!(avatar.facings.contains_key("back"));
        assert!(avatar.facings.contains_key("left"));
        assert!(avatar.facings.contains_key("right"));
        assert_ne!(
            avatar.pose("left", 1).art,
            avatar.pose("left", 0).art,
            "walk frame should differ from idle"
        );
    }

    #[test]
    fn palette_has_the_avatar_accent_colors() {
        let data = Data::load().expect("assets");
        assert_eq!(data.colors.get(&'r'), Some(&(255, 56, 56)));
        assert_eq!(data.colors.get(&'R'), Some(&(255, 116, 116)));
    }

    #[test]
    fn mushroom_has_walk_variants() {
        let data = Data::load().expect("assets");
        let mushy = data.opponent("mushroom_baby").expect("mushroom_baby");
        assert!(mushy.variants.contains_key("primary"));
        assert!(mushy.variants.contains_key("a"));
        assert!(mushy.variants.contains_key("b"));
    }

    #[test]
    fn triggers_need_the_right_row() {
        let data = Data::load().expect("assets");
        assert!(data.active_trigger(471, 30).is_some(), "shop on Ave A");
        assert_ne!(
            data.active_trigger(58, 15).map(|t| t.kind.as_str()),
            Some("shop"),
            "same x on Main Street must not open the shop"
        );
        assert!(data.active_trigger(515, 30).is_some(), "Mushy's door");
        assert!(data.active_trigger(515, 50).is_none(), "wrong avenue");
    }
}
