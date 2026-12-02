//! Content loading.
//!
//! The Python game ships its art and stats as JSON (`legacy/data/*.json`).
//! A port should not re-invent them, so this module reads the same files and
//! exposes only what the terminal slice needs. Assets are looked up by walking
//! up from the current directory, so `cargo run` works from `rust/`.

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

pub struct Data {
    pub root: PathBuf,
    pub objects: HashMap<String, Sprite>,
    pub colors: HashMap<char, (u8, u8, u8)>,
    pub opponents: HashMap<String, Opponent>,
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

impl Data {
    pub fn load() -> Result<Data, String> {
        let cwd = std::env::current_dir().map_err(|e| e.to_string())?;
        let mut dir = cwd.clone();
        let mut found = None;
        for _ in 0..6 {
            let candidate = dir.join("legacy").join("data");
            if candidate.join("objects.json").exists() {
                found = Some(dir.clone());
                break;
            }
            match dir.parent() {
                Some(p) => dir = p.to_path_buf(),
                None => break,
            }
        }
        let root = found.ok_or_else(|| {
            format!(
                "could not find legacy/data/objects.json above {}\nrun from rust/ or the repo root",
                cwd.display()
            )
        })?;
        let data_dir = root.join("legacy").join("data");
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

        Ok(Data {
            root,
            objects,
            colors,
            opponents,
        })
    }

    pub fn obj(&self, id: &str) -> Option<&Sprite> {
        self.objects.get(id)
    }

    pub fn opponent(&self, id: &str) -> Option<&Opponent> {
        self.opponents.get(id)
    }

    pub fn save_path(&self) -> PathBuf {
        self.root.join("saves").join("rust-slot1.json")
    }
}
