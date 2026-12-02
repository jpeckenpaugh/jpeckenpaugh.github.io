//! One battle, resolved the way the Python game resolves it: stat-based
//! damage, a shared log, and a two-panel layout (commands left, log right).
//!
//! The layout is deliberately non-overlapping. The deployed `ui_v08` version
//! draws its 40-column log at x=60 and then draws the command box on top of it,
//! which clips the log's first characters; this port keeps the panels adjacent.

use crate::canvas::{Canvas, BLUE, BORDER, BRIGHT_GREEN, DIM, GREEN, RED, WHITE, YELLOW};
use crate::data::Data;
use crate::world::{panel, Player, SCREEN_H, SCREEN_W};

#[derive(Clone, Copy, PartialEq)]
pub enum Phase {
    Player,
    Victory,
    Defeat,
}

pub struct Enemy {
    pub name: String,
    pub level: i32,
    pub hp: i32,
    pub max_hp: i32,
    pub atk: i32,
    pub defense: i32,
    pub art: Vec<String>,
    pub mask: Vec<String>,
}

impl Enemy {
    pub fn alive(&self) -> bool {
        self.hp > 0
    }
}

pub struct Battle {
    pub enemies: Vec<Enemy>,
    pub mushy_hp: i32,
    pub mushy_max_hp: i32,
    pub mushy_mp: i32,
    pub mushy_max_mp: i32,
    pub log: Vec<String>,
    pub cursor: usize,
    pub phase: Phase,
    pub reward_gp: i32,
    pub reward_xp: i32,
    rng: Rng,
}

struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u32 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.0 = x;
        (x >> 16) as u32
    }
    fn range(&mut self, n: u32) -> u32 {
        if n == 0 {
            0
        } else {
            self.next() % n
        }
    }
}

impl Battle {
    pub fn new(data: &Data, count: usize) -> Self {
        let template = data.opponent("baby_crow").cloned();
        let mut enemies = Vec::new();
        for _ in 0..count.max(1) {
            let (name, lvl, hp, atk, def, art, mask) = match &template {
                Some(o) => (
                    o.name.clone(),
                    o.level,
                    o.hp,
                    o.atk,
                    o.defense,
                    o.art.clone(),
                    o.mask.clone(),
                ),
                None => (
                    "Baby Crow".into(),
                    1,
                    10,
                    8,
                    8,
                    vec![" ╱╲".into()],
                    vec![" gG".into()],
                ),
            };
            enemies.push(Enemy {
                name,
                level: lvl,
                hp,
                max_hp: hp,
                atk,
                defense: def,
                art,
                mask,
            });
        }
        let seed = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos() as u64)
            .unwrap_or(0x1234_5678)
            | 1;
        let mut b = Battle {
            enemies,
            mushy_hp: 20,
            mushy_max_hp: 20,
            mushy_mp: 10,
            mushy_max_mp: 10,
            log: Vec::new(),
            cursor: 0,
            phase: Phase::Player,
            reward_gp: 25,
            reward_xp: 40,
            rng: Rng(seed),
        };
        let names: Vec<String> = b.enemies.iter().map(|e| e.name.clone()).collect();
        let arrival = template
            .as_ref()
            .map(|o| o.arrival.clone())
            .unwrap_or_else(|| "flutters into view".into());
        if names.len() > 1 {
            let base = template
                .as_ref()
                .map(|o| o.name.clone())
                .unwrap_or_else(|| "Baby Crow".into());
            b.push_log(format!("{} {}s flutter into view.", names.len(), base));
        } else {
            b.push_log(format!("{} {}.", names.join(" and "), arrival));
        }
        b
    }

    pub fn actions() -> [&'static str; 3] {
        ["Attack", "Magic Spark", "Defend"]
    }

    fn push_log(&mut self, line: String) {
        self.log.push(line);
        if self.log.len() > 9 {
            self.log.remove(0);
        }
    }

    fn first_alive(&self) -> Option<usize> {
        self.enemies.iter().position(|e| e.alive())
    }

    fn damage(atk: i32, def: i32, rng: &mut Rng, bonus: u32) -> i32 {
        ((atk - def).max(0) / 2 + 1) + rng.range(bonus + 1) as i32
    }

    /// Resolve the selected command, then the companions and enemies.
    pub fn act(&mut self, action: usize, player: &mut Player) {
        if self.phase != Phase::Player {
            return;
        }
        match action {
            0 => {
                if let Some(i) = self.first_alive() {
                    let dmg = Self::damage(5, self.enemies[i].defense, &mut self.rng, 1);
                    self.enemies[i].hp -= dmg;
                    let name = self.enemies[i].name.clone();
                    self.push_log(format!("{} hits {} for {} damage.", player.name, name, dmg));
                }
            }
            1 => {
                if player.mp >= 3 {
                    player.mp -= 3;
                    if let Some(i) = self.first_alive() {
                        let dmg = 6 + self.rng.range(3) as i32;
                        self.enemies[i].hp -= dmg;
                        let name = self.enemies[i].name.clone();
                        self.push_log(format!(
                            "{} casts Magic Spark on {} for {} damage.",
                            player.name, name, dmg
                        ));
                    }
                } else {
                    self.push_log("Not enough MP for Magic Spark.".into());
                    return;
                }
            }
            _ => {
                self.push_log(format!("{} braces for impact.", player.name));
            }
        }

        // Mushy takes a swing at a living enemy.
        if let Some(i) = self.first_alive() {
            let dmg = Self::damage(6, self.enemies[i].defense, &mut self.rng, 1);
            self.enemies[i].hp -= dmg;
            let name = self.enemies[i].name.clone();
            self.push_log(format!("Mushy strikes {} for {} damage.", name, dmg));
        }

        if self.enemies.iter().all(|e| !e.alive()) {
            self.phase = Phase::Victory;
            player.gp += self.reward_gp;
            player.xp += self.reward_xp;
            self.push_log(format!(
                "Victory! +{} XP, +{} GP.",
                self.reward_xp, self.reward_gp
            ));
            while player.xp >= 100 {
                player.xp -= 100;
                player.level += 1;
                player.max_hp += 5;
                player.hp = player.max_hp;
                player.max_mp += 2;
                player.mp = player.max_mp;
                self.push_log(format!("{} reaches level {}!", player.name, player.level));
            }
            player.quest_done = true;
            return;
        }

        // Enemies act; `action_chance` in the data is 0.5 for a Baby Crow.
        let count = self.enemies.len();
        for idx in 0..count {
            if !self.enemies[idx].alive() {
                continue;
            }
            if self.rng.range(100) >= 50 {
                let name = self.enemies[idx].name.clone();
                self.push_log(format!("{} hesitates.", name));
                continue;
            }
            let hit_player = self.rng.range(100) < 70 || self.mushy_hp <= 0;
            let atk = self.enemies[idx].atk;
            let dmg = Self::damage(atk, if hit_player { 5 } else { 4 }, &mut self.rng, 1);
            if hit_player {
                player.hp -= dmg;
                self.push_log(format!(
                    "{} hits {} for {} damage.",
                    self.enemies[idx].name, player.name, dmg
                ));
            } else {
                self.mushy_hp -= dmg;
                self.push_log(format!(
                    "{} hits Mushy for {} damage.",
                    self.enemies[idx].name, dmg
                ));
            }
        }

        player.hp = player.hp.max(0);
        self.mushy_hp = self.mushy_hp.max(0);
        if player.hp <= 0 {
            self.phase = Phase::Defeat;
            self.push_log("You fall to the ground...".into());
        }
    }
}

fn wrap(text: &str, width: usize) -> Vec<String> {
    let mut out = Vec::new();
    let mut line = String::new();
    for word in text.split_whitespace() {
        if !line.is_empty() && line.chars().count() + 1 + word.chars().count() > width {
            out.push(line);
            line = String::new();
        }
        if !line.is_empty() {
            line.push(' ');
        }
        line.push_str(word);
    }
    if !line.is_empty() {
        out.push(line);
    }
    out
}

pub fn draw_battle(canvas: &mut Canvas, data: &Data, battle: &Battle, player: &Player) {
    canvas.clear();

    // Forest backdrop built from the same object art.
    if let Some(tree) = data.obj("tree_large") {
        for (i, x) in [2, 30, 88].iter().enumerate() {
            let y = 7 + (i as i32 % 2) * 2;
            // Keep the far-right tree out of the enemy nameplates.
            if *x + 12 < SCREEN_W {
                canvas.sprite(*x, y, &tree.art, &tree.mask, &data.colors, GREEN);
            }
        }
    }
    for y in 16..SCREEN_H {
        for x in 0..SCREEN_W {
            let h = ((x as u32).wrapping_mul(37) ^ (y as u32).wrapping_mul(91)) % 29;
            if h == 0 {
                canvas.put(x, y, '~', (78, 140, 78));
            }
        }
    }

    // Enemies. Nameplate + HP bar above each sprite.
    let slots = [(52, 12), (74, 13), (62, 14)];
    for (i, enemy) in battle.enemies.iter().enumerate() {
        if !enemy.alive() {
            continue;
        }
        let (x, y) = slots[i % slots.len()];
        canvas.sprite(x, y, &enemy.art, &enemy.mask, &data.colors, WHITE);
        let label = format!("{} Lv{}", enemy.name, enemy.level);
        canvas.text(x - 2, y - 4, &label, WHITE);
        canvas.text(x - 2, y - 3, "HP", RED);
        canvas.bar(x + 1, y - 3, 10, enemy.hp, enemy.max_hp, BRIGHT_GREEN);
        canvas.text(
            x + 12,
            y - 3,
            &format!("{}/{}", enemy.hp, enemy.max_hp),
            DIM,
        );
    }

    // Left: commands + party status. Right: log. They do not overlap.
    panel(canvas, 1, 16, 36, 12, &player.name, BORDER);
    canvas.text(3, 17, "HP", RED);
    canvas.bar(6, 17, 12, player.hp, player.max_hp, BRIGHT_GREEN);
    canvas.text(19, 17, &format!("{}/{}", player.hp, player.max_hp), WHITE);
    canvas.text(3, 18, "MP", BLUE);
    canvas.bar(6, 18, 12, player.mp, player.max_mp, BLUE);
    canvas.text(19, 18, &format!("{}/{}", player.mp, player.max_mp), WHITE);

    for (i, action) in Battle::actions().iter().enumerate() {
        let y = 20 + i as i32;
        let label = format!("[ {} ]", action);
        if i == battle.cursor {
            canvas.text(3, y, &label, YELLOW);
        } else {
            canvas.text(3, y, &format!("  {}  ", action), WHITE);
        }
    }
    // Mushy status tucks under the commands.
    canvas.text(3, 24, "Mushy", (220, 160, 150));
    canvas.bar(
        9,
        24,
        10,
        battle.mushy_hp,
        battle.mushy_max_hp,
        BRIGHT_GREEN,
    );
    canvas.text(
        20,
        24,
        &format!("{}/{}", battle.mushy_hp, battle.mushy_max_hp),
        WHITE,
    );
    canvas.text(3, 25, "MP", BLUE);
    canvas.bar(6, 25, 10, battle.mushy_mp, battle.mushy_max_mp, BLUE);
    canvas.text(3, 26, "[ A / Confirm ]  S / Back", DIM);

    panel(canvas, 38, 16, 61, 12, "Battle Log", (150, 150, 190));
    let mut y = 17;
    let mut lines: Vec<String> = Vec::new();
    for entry in &battle.log {
        for part in wrap(entry, 57) {
            lines.push(part);
        }
    }
    let start = lines.len().saturating_sub(9);
    for line in &lines[start..] {
        canvas.text(40, y, line, WHITE);
        y += 1;
        if y >= 27 {
            break;
        }
    }
}

pub fn draw_victory_overlay(canvas: &mut Canvas, gp: i32, xp: i32) {
    let w = 52;
    let h = 8;
    let x = (SCREEN_W - w) / 2;
    let y = 18;
    canvas.frame(x, y, w, h, "Victory", BRIGHT_GREEN);
    canvas.text_center(y + 2, &format!("+{} XP    +{} GP", xp, gp), YELLOW);
    canvas.text_center(y + 4, "Mushy nods. The crows scatter.", WHITE);
    canvas.text_center(y + h - 2, "[ A / Back to the street ]", DIM);
}

pub fn draw_defeat_overlay(canvas: &mut Canvas) {
    let w = 52;
    let h = 8;
    let x = (SCREEN_W - w) / 2;
    let y = 18;
    canvas.frame(x, y, w, h, "Defeat", RED);
    canvas.text_center(y + 2, "The crows leave you in the grass.", WHITE);
    canvas.text_center(y + 4, "You wake up back on the street.", DIM);
    canvas.text_center(y + h - 2, "[ A / Return ]", DIM);
}
