//! One battle, resolved the way the Python game resolves it: stat-based
//! damage, a shared log, and a two-panel layout (commands left, log right).
//!
//! The layout is deliberately non-overlapping. The deployed `ui_v08` version
//! draws its 40-column log at x=60 and then draws the command box on top of it,
//! which clips the log's first characters; this port keeps the panels adjacent.
//!
//! Turn flow:
//!   Commands -> Attack | Spells | Items | Defend | Flee
//!   Spells   -> Magic Spark / Healing Touch
//!   Items    -> healing items the player is carrying
//!   Targeting-> pick a living enemy (only when more than one is alive)
//!   resolve  -> player, Mushy, enemies, win/lose check

use crate::canvas::{Canvas, BLUE, BORDER, BRIGHT_GREEN, DIM, GREEN, RED, WHITE, YELLOW};
use crate::data::{Data, ItemDef};
use crate::world::{panel, Player, SCREEN_H, SCREEN_W};

pub const COMMANDS: [&str; 5] = ["Attack", "Spells", "Items", "Defend", "Flee"];
/// (name, MP cost, blurb)
pub const SPELLS: [(&str, i32, &str); 2] = [
    ("Magic Spark", 3, "6-8 damage"),
    ("Healing Touch", 4, "restore 10 HP"),
];

#[derive(Clone, Copy, PartialEq)]
pub enum Phase {
    Player,
    Victory,
    Defeat,
    Fled,
}

#[derive(Clone, Copy, PartialEq)]
pub enum Menu {
    Commands,
    Spells,
    Items,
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
    pub menu: Menu,
    pub targeting: bool,
    pub target: usize,
    pub phase: Phase,
    pub reward_gp: i32,
    pub reward_xp: i32,
    pub item_defs: Vec<ItemDef>,
    /// Set false for optional encounters that should not complete quest 00.
    pub mark_quest: bool,
    pending_action: usize,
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
    pub fn new(data: &Data, opponent_id: &str, count: usize, player: &Player) -> Self {
        let template = data.opponent(opponent_id).cloned();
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
        let mut item_defs: Vec<ItemDef> = player
            .inventory
            .keys()
            .filter_map(|id| data.item(id).cloned())
            .filter(|d| d.hp > 0 || d.mp > 0)
            .collect();
        item_defs.sort_by(|a, b| a.name.cmp(&b.name));
        let mut b = Battle {
            enemies,
            mushy_hp: player.mushy_hp,
            mushy_max_hp: player.mushy_max_hp,
            mushy_mp: player.mushy_mp,
            mushy_max_mp: player.mushy_max_mp,
            log: Vec::new(),
            cursor: 0,
            menu: Menu::Commands,
            targeting: false,
            target: 0,
            phase: Phase::Player,
            reward_gp: 25,
            reward_xp: 40,
            item_defs,
            mark_quest: true,
            pending_action: 0,
            rng: Rng(seed),
        };
        b.target = b.first_alive().unwrap_or(0);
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

    pub fn menu_len(&self) -> usize {
        match self.menu {
            Menu::Commands => COMMANDS.len(),
            Menu::Spells => SPELLS.len(),
            Menu::Items => self.item_defs.len().max(1),
        }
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

    /// Up/down in the current menu (commands, spells, or items).
    pub fn move_cursor(&mut self, delta: i32) {
        if self.targeting {
            return;
        }
        let len = self.menu_len() as i32;
        self.cursor = (self.cursor as i32 + delta).clamp(0, len - 1) as usize;
    }

    /// Left/right while targeting, wrapped to living enemies.
    pub fn move_target(&mut self, delta: i32) {
        if !self.targeting {
            return;
        }
        let alive: Vec<usize> = self
            .enemies
            .iter()
            .enumerate()
            .filter(|(_, e)| e.alive())
            .map(|(i, _)| i)
            .collect();
        if alive.is_empty() {
            return;
        }
        let pos = alive.iter().position(|&i| i == self.target).unwrap_or(0);
        let next = (pos as i32 + delta).rem_euclid(alive.len() as i32) as usize;
        self.target = alive[next];
    }

    /// Back/cancel: leave targeting, or back out of a submenu.
    pub fn cancel(&mut self) {
        if self.targeting {
            self.targeting = false;
        } else if self.menu != Menu::Commands {
            self.menu = Menu::Commands;
            self.cursor = 0;
        }
    }

    /// Confirm the highlighted entry. Resolves a turn only when the choice is
    /// complete (no pending target).
    pub fn confirm(&mut self, player: &mut Player) {
        if self.phase != Phase::Player {
            return;
        }
        if self.targeting {
            self.targeting = false;
            let (action, target) = (self.pending_action, self.target);
            self.resolve(action, target, player);
            return;
        }
        match self.menu {
            Menu::Commands => match self.cursor {
                0 => self.begin(0, player),
                1 => {
                    self.menu = Menu::Spells;
                    self.cursor = 0;
                }
                2 => {
                    self.menu = Menu::Items;
                    self.cursor = 0;
                }
                3 => self.resolve(2, 0, player),
                _ => self.try_flee(player),
            },
            Menu::Spells => {
                if player.weapon != "staff" {
                    self.push_log("You know no spells yet.".into());
                    return;
                }
                let (_, cost, _) = SPELLS[self.cursor];
                if player.mp < cost {
                    self.push_log("Not enough MP for that spell.".into());
                    return;
                }
                let action = if self.cursor == 0 { 1 } else { 3 };
                self.begin(action, player);
            }
            Menu::Items => {
                let idx = self.cursor;
                self.use_item(idx, player);
            }
        }
    }

    /// Attack/spells need a target when more than one enemy is alive.
    fn begin(&mut self, action: usize, player: &mut Player) {
        let alive = self.enemies.iter().filter(|e| e.alive()).count();
        if alive > 1 {
            self.targeting = true;
            self.pending_action = action;
            self.menu = Menu::Commands;
            if !self
                .enemies
                .get(self.target)
                .map(|e| e.alive())
                .unwrap_or(false)
            {
                self.target = self.first_alive().unwrap_or(0);
            }
        } else {
            let target = self.first_alive().unwrap_or(0);
            self.resolve(action, target, player);
        }
    }

    fn use_item(&mut self, idx: usize, player: &mut Player) {
        let Some(def) = self.item_defs.get(idx).cloned() else {
            return;
        };
        let qty = player.inventory.get(&def.id).copied().unwrap_or(0);
        if qty <= 0 {
            self.push_log(format!("No {} left.", def.name));
            return;
        }
        if let Some(slot) = player.inventory.get_mut(&def.id) {
            *slot -= 1;
        }
        let hp = def.hp.min(player.max_hp - player.hp).max(0);
        let mp = def.mp.min(player.max_mp - player.mp).max(0);
        player.hp += hp;
        player.mp += mp;
        self.push_log(format!(
            "{} drinks {}. +{} HP, +{} MP.",
            player.name, def.name, hp, mp
        ));
        self.menu = Menu::Commands;
        self.after_player(player);
    }

    fn try_flee(&mut self, player: &mut Player) {
        if self.rng.range(100) < 50 {
            self.phase = Phase::Fled;
            self.push_log("You slip away into the trees.".into());
            self.finish_turn();
        } else {
            self.push_log("You couldn't get away!".into());
            self.after_player(player);
        }
    }

    fn resolve(&mut self, action: usize, target: usize, player: &mut Player) {
        match action {
            0 => {
                if let Some(enemy) = self.enemies.get_mut(target) {
                    if enemy.alive() {
                        let dmg = Self::damage(player.atk, enemy.defense, &mut self.rng, 1);
                        enemy.hp -= dmg;
                        let name = enemy.name.clone();
                        self.push_log(format!("{} hits {} for {} damage.", player.name, name, dmg));
                    }
                }
            }
            1 => {
                if player.mp < 3 {
                    self.push_log("Not enough MP for Magic Spark.".into());
                    return;
                }
                player.mp -= 3;
                if let Some(enemy) = self.enemies.get_mut(target) {
                    if enemy.alive() {
                        let dmg = 6 + self.rng.range(3) as i32;
                        enemy.hp -= dmg;
                        let name = enemy.name.clone();
                        self.push_log(format!(
                            "{} casts Magic Spark on {} for {} damage.",
                            player.name, name, dmg
                        ));
                    }
                }
            }
            2 => self.push_log(format!("{} braces for impact.", player.name)),
            _ => {
                if player.mp < 4 {
                    self.push_log("Not enough MP for Healing Touch.".into());
                    return;
                }
                player.mp -= 4;
                let healed = 10.min(player.max_hp - player.hp).max(0);
                player.hp += healed;
                self.push_log(format!(
                    "{} casts Healing Touch and recovers {} HP.",
                    player.name, healed
                ));
            }
        }
        self.after_player(player);
    }

    /// Mushy's turn, then the enemies'. Shared by every completed action.
    fn after_player(&mut self, player: &mut Player) {
        if let Some(i) = self.first_alive() {
            let dmg = Self::damage(
                6 + player.recruits,
                self.enemies[i].defense,
                &mut self.rng,
                1,
            );
            self.enemies[i].hp -= dmg;
            let name = self.enemies[i].name.clone();
            self.push_log(format!("Mushy strikes {} for {} damage.", name, dmg));
        }

        if player.beba {
            let p_missing = player.max_hp - player.hp;
            let m_missing = self.mushy_max_hp - self.mushy_hp;
            if p_missing >= m_missing && p_missing > 0 {
                let healed = 3.min(p_missing);
                player.hp += healed;
                self.push_log(format!(
                    "Beba sprinkles fairy dust. {} recovers {} HP.",
                    player.name, healed
                ));
            } else if m_missing > 0 {
                let healed = 3.min(m_missing);
                self.mushy_hp += healed;
                self.push_log(format!(
                    "Beba sprinkles fairy dust. Mushy recovers {} HP.",
                    healed
                ));
            }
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
            if self.mark_quest {
                player.quest_done = true;
            }
            self.finish_turn();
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
            let dmg = Self::damage(
                atk,
                if hit_player { player.defense } else { 4 },
                &mut self.rng,
                1,
            );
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
        self.finish_turn();
    }

    fn finish_turn(&mut self) {
        self.targeting = false;
        self.menu = Menu::Commands;
        self.cursor = 0;
        self.target = self.first_alive().unwrap_or(0);
    }
}

fn truncate(text: &str, width: usize) -> String {
    if text.chars().count() <= width {
        text.to_string()
    } else {
        let mut out: String = text.chars().take(width.saturating_sub(1)).collect();
        out.push('…');
        out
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

    // Enemies. Nameplate + HP bar above each sprite; the selected target is
    // marked with a caret and a brighter name.
    let slots = [(52, 12), (74, 13), (62, 14)];
    for (i, enemy) in battle.enemies.iter().enumerate() {
        if !enemy.alive() {
            continue;
        }
        let (x, y) = slots[i % slots.len()];
        canvas.sprite(x, y, &enemy.art, &enemy.mask, &data.colors, WHITE);
        let selected = battle.targeting && i == battle.target;
        let label = if selected {
            format!(">{} Lv{}", enemy.name, enemy.level)
        } else {
            format!(" {} Lv{}", enemy.name, enemy.level)
        };
        canvas.text(x - 2, y - 4, &label, if selected { YELLOW } else { WHITE });
        canvas.text(x - 2, y - 3, "HP", RED);
        canvas.bar(x + 1, y - 3, 10, enemy.hp, enemy.max_hp, BRIGHT_GREEN);
        canvas.text(
            x + 12,
            y - 3,
            &format!("{}/{}", enemy.hp, enemy.max_hp),
            DIM,
        );
    }

    // Mushy stands on the party side. The sprite changes after fusion.
    let form = if player.mushy_evolved {
        "mushroom_teen"
    } else {
        "mushroom_baby"
    };
    if let Some(mushy) = data.opponent(form) {
        let h = mushy.art.len() as i32;
        canvas.sprite(16, 16 - h, &mushy.art, &mushy.mask, &data.colors, WHITE);
    }

    // Left: commands + party status. Right: log. They do not overlap.
    let title = match battle.menu {
        Menu::Commands => player.name.clone(),
        Menu::Spells => "Spells".to_string(),
        Menu::Items => "Items".to_string(),
    };
    panel(canvas, 1, 16, 36, 12, &title, BORDER);
    canvas.text(3, 17, "HP", RED);
    canvas.bar(6, 17, 12, player.hp, player.max_hp, BRIGHT_GREEN);
    canvas.text(19, 17, &format!("{}/{}", player.hp, player.max_hp), WHITE);
    canvas.text(3, 18, "MP", BLUE);
    canvas.bar(6, 18, 12, player.mp, player.max_mp, BLUE);
    canvas.text(19, 18, &format!("{}/{}", player.mp, player.max_mp), WHITE);
    if player.beba {
        canvas.text(26, 18, "Beba✚", (232, 160, 220));
    }

    match battle.menu {
        Menu::Commands => {
            for (i, action) in COMMANDS.iter().enumerate() {
                let y = 19 + i as i32;
                if i == battle.cursor {
                    canvas.text(3, y, &format!("[ {} ]", action), YELLOW);
                } else {
                    canvas.text(3, y, &format!("  {}  ", action), WHITE);
                }
            }
        }
        Menu::Spells => {
            if player.weapon != "staff" {
                canvas.text(3, 19, "  (no spells known)  ", DIM);
                canvas.text(5, 20, "Choose the Mycostaff.", DIM);
            } else {
                for (i, (name, cost, blurb)) in SPELLS.iter().enumerate() {
                    let y = 19 + i as i32 * 2;
                    let affordable = player.mp >= *cost;
                    let text = format!("{}  {} MP", name, cost);
                    if i == battle.cursor {
                        canvas.text(
                            3,
                            y,
                            &format!("[ {} ]", text),
                            if affordable { YELLOW } else { DIM },
                        );
                    } else {
                        canvas.text(
                            3,
                            y,
                            &format!("  {}  ", text),
                            if affordable { WHITE } else { DIM },
                        );
                    }
                    canvas.text(5, y + 1, blurb, DIM);
                }
            }
        }
        Menu::Items => {
            if battle.item_defs.is_empty() {
                canvas.text(3, 19, "  (no items)  ", DIM);
            }
            for (i, def) in battle.item_defs.iter().enumerate() {
                let y = 19 + i as i32 * 2;
                let qty = player.inventory.get(&def.id).copied().unwrap_or(0);
                let text = format!("{} x{}", def.name, qty);
                if i == battle.cursor {
                    canvas.text(
                        3,
                        y,
                        &format!("[ {} ]", text),
                        if qty > 0 { YELLOW } else { DIM },
                    );
                } else {
                    canvas.text(
                        3,
                        y,
                        &format!("  {}  ", text),
                        if qty > 0 { WHITE } else { DIM },
                    );
                }
                canvas.text(5, y + 1, &truncate(&def.desc, 29), DIM);
            }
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

    let hint = if battle.targeting {
        "←/→ target  A ok  S back"
    } else if battle.menu == Menu::Commands {
        "A confirm   S back"
    } else {
        "A use   S back"
    };
    canvas.text(3, 26, hint, DIM);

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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::Data;

    fn setup(count: usize) -> (Data, Player, Battle) {
        let data = Data::load().expect("assets");
        let player = Player::default();
        let battle = Battle::new(&data, "baby_crow", count, &player);
        (data, player, battle)
    }

    #[test]
    fn damage_is_never_zero() {
        let mut rng = Rng(1);
        for atk in 1..20 {
            for def in 0..30 {
                let d = Battle::damage(atk, def, &mut rng, 1);
                assert!(d >= 1, "damage floor broke for atk={atk} def={def}");
                assert!(d <= 25, "damage blew up for atk={atk} def={def}: {d}");
            }
        }
    }

    #[test]
    fn target_cycling_skips_dead_enemies() {
        let (_data, _player, mut b) = setup(3);
        b.enemies[1].hp = 0;
        b.targeting = true;
        b.target = 0;
        b.move_target(1);
        assert_eq!(b.target, 2, "dead enemy should be skipped");
        b.move_target(1);
        assert_eq!(b.target, 0, "targeting wraps");
        b.move_target(-1);
        assert_eq!(b.target, 2, "wraps backwards");
    }

    #[test]
    fn battle_terminates_and_rewards() {
        let (_data, mut player, mut b) = setup(2);
        let mut turns = 0;
        while b.phase == Phase::Player && turns < 200 {
            b.confirm(&mut player);
            turns += 1;
        }
        assert!(turns < 200, "battle did not terminate");
        match b.phase {
            Phase::Victory => assert!(player.quest_done && player.xp > 0 && player.gp > 100),
            Phase::Defeat => assert_eq!(player.hp, 0),
            Phase::Fled => {}
            Phase::Player => panic!("unreachable"),
        }
    }

    #[test]
    fn spell_menu_costs_mp() {
        let (_data, mut player, mut b) = setup(1);
        player.mp = 10;
        player.weapon = "staff".to_string();
        b.menu = Menu::Spells;
        b.cursor = 0;
        b.confirm(&mut player);
        assert_eq!(player.mp, 7, "Magic Spark costs 3 MP");
    }

    #[test]
    fn healing_caps_at_max_hp() {
        let (_data, mut player, mut b) = setup(1);
        player.hp = 18;
        player.mp = 10;
        player.weapon = "staff".to_string();
        b.menu = Menu::Spells;
        b.cursor = 1;
        b.confirm(&mut player);
        assert!(player.hp <= player.max_hp);
        assert_eq!(player.mp, 6, "Healing Touch costs 4 MP");
    }

    #[test]
    fn items_are_consumed_and_heal() {
        let (_data, mut player, mut b) = setup(1);
        player.hp = 10;
        let tea = b
            .item_defs
            .iter()
            .position(|d| d.id == "mushroom_tea")
            .expect("mushroom tea loaded from items.json");
        let before = player.inventory["mushroom_tea"];
        b.menu = Menu::Items;
        b.cursor = tea;
        b.confirm(&mut player);
        assert_eq!(player.inventory["mushroom_tea"], before - 1);
        assert!(
            b.log.iter().any(|l| l.contains("drinks Mushroom Tea")),
            "the item use should be logged"
        );
    }

    #[test]
    fn spells_require_the_staff() {
        let (_data, mut player, mut b) = setup(1);
        player.weapon = String::new();
        player.mp = 10;
        b.menu = Menu::Spells;
        b.cursor = 0;
        b.confirm(&mut player);
        assert_eq!(player.mp, 10, "no staff means no MP spend");
        assert!(b.log.iter().any(|l| l.contains("no spells")));
    }

    #[test]
    fn mushy_carries_its_hp_into_battle() {
        let data = Data::load().expect("assets");
        let mut player = Player::default();
        player.mushy_hp = 4;
        player.mushy_max_hp = 12;
        let b = Battle::new(&data, "baby_crow", 1, &player);
        assert_eq!(b.mushy_hp, 4);
        assert_eq!(b.mushy_max_hp, 12);
    }

    #[test]
    fn beba_heals_during_a_turn() {
        let (_data, mut player, mut b) = setup(1);
        player.beba = true;
        player.hp = 10;
        b.mushy_hp = 10;
        b.confirm(&mut player);
        assert!(
            b.log.iter().any(|l| l.contains("Beba")),
            "Beba should act when the party is hurt"
        );
    }

    #[test]
    fn string_and_object_dialogs_both_parse() {
        let data = Data::load().expect("assets");
        let q = data.quest("island_01_quest_01a").expect("follow-up quest");
        assert!(!q.dialog.is_empty(), "string dialog entries were dropped");
    }

    #[test]
    fn quest_data_drives_the_encounter() {
        let data = Data::load().expect("assets");
        let q = data.quest("island_01_quest_00").expect("quest 00");
        assert_eq!(q.title, "A Crow and a Mushroom");
        assert_eq!(q.opponent, "baby_crow");
        assert!(q.dialog.len() >= 4);
    }
}
