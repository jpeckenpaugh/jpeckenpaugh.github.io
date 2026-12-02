//! Content loading.
//!
//! The Python game ships its art, stats, items, and quests as JSON. A port
//! should not re-invent them, so this module reads the same files and exposes
//! only what the terminal slice needs. It prefers `docs/data` (the current
//! source of truth) and falls back to `legacy/data` for older checkouts.

use std::collections::HashMap;
use std::path::PathBuf;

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

pub struct Data {
    pub root: PathBuf,
    pub objects: HashMap<String, Sprite>,
    pub colors: HashMap<char, (u8, u8, u8)>,
    pub opponents: HashMap<String, Opponent>,
    pub items: HashMap<String, ItemDef>,
    pub quests: HashMap<String, Quest>,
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
    Sprite {
        art: strings(&v["art"]),
        mask: strings(&v["color_mask"]),
    }
}

/// Walk up from the working directory and pick the newest data directory that
/// actually contains content.
fn find_data_dir() -> Result<(PathBuf, PathBuf), String> {
    let cwd = std::env::current_dir().map_err(|e| e.to_string())?;
    let mut dir = cwd.clone();
    for _ in 0..6 {
        for candidate in ["docs/data", "legacy/data"] {
            let data = dir.join(candidate);
            if data.join("objects.json").exists() {
                return Ok((dir, data));
            }
        }
        match dir.parent() {
            Some(p) => dir = p.to_path_buf(),
            None => break,
        }
    }
    Err(format!(
        "could not find docs/data or legacy/data above {}\nrun from rust/ or the repo root",
        cwd.display()
    ))
}

impl Data {
    pub fn load() -> Result<Data, String> {
        let (root, data_dir) = find_data_dir()?;
        let read = |f: &str| -> Result<Value, String> {
            let p = data_dir.join(f);
            let text =
                std::fs::read_to_string(&p).map_err(|e| format!("read {}: {}", p.display(), e))?;
            serde_json::from_str(&text).map_err(|e| format!("parse {}: {}", p.display(), e))
        };

        let objects_json = read("objects.json")?;
        let mut objects = HashMap::new();
        if let Some(map) = objects_json.as_object() {
            for (k, v) in map {
                if v.get("art").is_some() {
                    objects.insert(k.clone(), sprite(v));
                }
            }
        }

        let colors_json = read("colors.json")?;
        let mut colors = HashMap::new();
        if let Some(map) = colors_json.as_object() {
            for (k, v) in map {
                let ch = k.chars().next().unwrap_or(' ');
                let h = v.get("hex").and_then(|x| x.as_str()).unwrap_or("#c8c8c8");
                colors.insert(ch, hex(h));
            }
        }

        let opp_json = read("opponents.json")?;
        let mut opponents = HashMap::new();
        if let Some(map) = opp_json.get("base_opponents").and_then(|v| v.as_object()) {
            for (k, v) in map {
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
                    // Later quests use both forms in the same file.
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

        Ok(Data {
            root,
            objects,
            colors,
            opponents,
            items,
            quests,
        })
    }

    pub fn obj(&self, id: &str) -> Option<&Sprite> {
        self.objects.get(id)
    }

    pub fn opponent(&self, id: &str) -> Option<&Opponent> {
        self.opponents.get(id)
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
}
