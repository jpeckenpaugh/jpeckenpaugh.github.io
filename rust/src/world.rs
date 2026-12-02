//! The street scene, the title screen, and the little dialog box.
//!
//! This is the readable "same place" as `travel_v01.py`: a 100x30 street with
//! houses, trees, a road, an address readout, and Mushy standing outside a door.
//! It is a slice, not a reimplementation: enough world to prove the port.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::canvas::{Canvas, BORDER, BRIGHT_GREEN, BROWN, CYAN, DIM, GREEN, RED, WHITE, YELLOW};
use crate::data::Data;
use crate::depth;

pub const SCREEN_W: i32 = 100;
pub const SCREEN_H: i32 = 30;
pub const WORLD_W: i32 = 1100;
pub const DOOR_X: i32 = 130;

#[derive(Clone, Serialize, Deserialize)]
pub struct Player {
    pub name: String,
    pub x: i32,
    /// Depth stop (5..200, step 5). Address and triggers depend on this.
    #[serde(default = "default_row")]
    pub row: i32,
    #[serde(default = "default_avatar")]
    pub avatar: String,
    pub hp: i32,
    pub max_hp: i32,
    pub mp: i32,
    pub max_mp: i32,
    pub gp: i32,
    pub xp: i32,
    pub level: i32,
    pub quest_done: bool,
    #[serde(default)]
    pub roaming_done: bool,
    /// Set after the post-quest follow-up dialog at Mushy's door.
    #[serde(default)]
    pub epilogue_done: bool,
    #[serde(default)]
    pub stat_points: i32,
    #[serde(default)]
    pub quest_01b_done: bool,
    #[serde(default)]
    pub quest_01c_started: bool,
    #[serde(default)]
    pub quest_01c_done: bool,
    #[serde(default)]
    pub quest_01d_done: bool,
    #[serde(default)]
    pub mushy_evolved: bool,
    /// Mini mushrooms recruited for quest 01c (0..=2).
    #[serde(default)]
    pub recruits: i32,
    /// "staff", "club", or "" before the quest choice. The staff unlocks
    /// spells; the club trades magic for attack.
    #[serde(default)]
    pub weapon: String,
    #[serde(default = "default_atk")]
    pub atk: i32,
    #[serde(default = "default_atk")]
    pub defense: i32,
    /// Gear already bought, so the shop cannot sell it twice.
    #[serde(default)]
    pub owned: BTreeMap<String, bool>,
    /// Beba the fairy joins after the Ave B fight and heals in battle.
    #[serde(default)]
    pub beba: bool,
    // Mushy's persisted state, seeded from followers.json values.
    #[serde(default = "default_mushy_hp")]
    pub mushy_hp: i32,
    #[serde(default = "default_mushy_hp")]
    pub mushy_max_hp: i32,
    #[serde(default = "default_mushy_mp")]
    pub mushy_mp: i32,
    #[serde(default = "default_mushy_mp")]
    pub mushy_max_mp: i32,
    /// Battle consumables, id -> count. `#[serde(default)]` keeps old saves valid.
    #[serde(default)]
    pub inventory: BTreeMap<String, i32>,
}

impl Default for Player {
    fn default() -> Self {
        Player {
            name: "Arin".into(),
            x: 20,
            row: 15,
            avatar: "player_01".into(),
            hp: 20,
            max_hp: 20,
            mp: 10,
            max_mp: 10,
            gp: 100,
            xp: 0,
            level: 1,
            quest_done: false,
            roaming_done: false,
            epilogue_done: false,
            stat_points: 0,
            quest_01b_done: false,
            quest_01c_started: false,
            quest_01c_done: false,
            quest_01d_done: false,
            mushy_evolved: false,
            recruits: 0,
            weapon: String::new(),
            atk: 5,
            defense: 5,
            owned: BTreeMap::new(),
            beba: false,
            mushy_hp: 12,
            mushy_max_hp: 12,
            mushy_mp: 6,
            mushy_max_mp: 6,
            inventory: BTreeMap::from([
                ("mushroom_tea".to_string(), 2),
                ("herbal_tea".to_string(), 1),
            ]),
        }
    }
}

impl Player {
    pub fn load(path: &std::path::Path) -> Option<Player> {
        let text = std::fs::read_to_string(path).ok()?;
        serde_json::from_str::<Player>(&text).ok()
    }

    pub fn write(&self, path: &std::path::Path) -> std::io::Result<()> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        std::fs::write(path, serde_json::to_string_pretty(self).unwrap_or_default())
    }
}

/// One page of dialog. Text is pre-wrapped by `Dialog::new`.
pub struct Dialog {
    pub title: String,
    pub pages: Vec<Vec<String>>,
    pub page: usize,
}

impl Dialog {
    pub fn new(title: &str, text: &str, width: usize) -> Self {
        let words: Vec<&str> = text.split_whitespace().collect();
        let mut lines = Vec::new();
        let mut line = String::new();
        for word in words {
            if !line.is_empty() && line.chars().count() + 1 + word.chars().count() > width {
                lines.push(line.trim_end().to_string());
                line.clear();
            }
            if !line.is_empty() {
                line.push(' ');
            }
            line.push_str(word);
        }
        if !line.is_empty() {
            lines.push(line);
        }
        let pages = lines.chunks(7).map(|c| c.to_vec()).collect::<Vec<_>>();
        Dialog {
            title: title.into(),
            pages: if pages.is_empty() {
                vec![vec![String::new()]]
            } else {
                pages
            },
            page: 0,
        }
    }

    pub fn at_end(&self) -> bool {
        self.page + 1 >= self.pages.len()
    }

    pub fn advance(&mut self) {
        if !self.at_end() {
            self.page += 1;
        }
    }
}

fn default_atk() -> i32 {
    5
}

fn default_mushy_hp() -> i32 {
    12
}

fn default_mushy_mp() -> i32 {
    6
}

fn default_row() -> i32 {
    15
}

fn default_avatar() -> String {
    "player_01".to_string()
}

/// Address comes from depth, as in travel_v01, not from x.
pub fn address(row: i32) -> String {
    depth::address(row)
}

/// What the counter stocks. Ids refer to `items.json`.
pub const SHOP_STOCK: [&str; 8] = [
    "mushroom_tea",
    "herbal_tea",
    "elixir",
    "cloth_robe",
    "iron_ring",
    "iron_sword",
    "wood_shield",
    "leather_armor",
];

impl Player {
    /// Spend one stat point. Returns a short confirmation, or an error.
    pub fn spend_point(&mut self, index: usize) -> Result<String, String> {
        if self.stat_points <= 0 {
            return Err("No stat points to spend.".into());
        }
        let label = match index {
            0 => {
                self.max_hp += 2;
                self.hp += 2;
                "HP +2"
            }
            1 => {
                self.max_mp += 2;
                self.mp += 2;
                "MP +2"
            }
            2 => {
                self.atk += 1;
                "ATK +1"
            }
            3 => {
                self.defense += 1;
                "DEF +1"
            }
            _ => return Err("Unknown stat.".into()),
        };
        self.stat_points -= 1;
        if self.stat_points == 0 && !self.quest_01b_done {
            self.quest_01b_done = true;
            self.xp += 50;
            return Ok(format!("{}. Quest complete! +50 XP", label));
        }
        Ok(format!("{}.", label))
    }

    /// Quest 01c: each won fight can convince one mini mushroom to join.
    pub fn recruit_mushroom(&mut self) -> i32 {
        if self.quest_01c_started && !self.quest_01c_done {
            self.recruits = (self.recruits + 1).min(2);
            if self.recruits >= 2 {
                self.quest_01c_done = true;
                self.xp += 50;
            }
        }
        self.recruits
    }

    /// Quest 01d: fuse the three mushrooms at the temple.
    pub fn fuse_mushrooms(&mut self) -> Result<String, String> {
        if self.quest_01d_done {
            return Err("Mushy has already evolved.".into());
        }
        if !self.quest_01c_done {
            return Err("Mushy needs two more mushrooms before fusing.".into());
        }
        self.quest_01d_done = true;
        self.mushy_evolved = true;
        self.mushy_max_hp += 6;
        self.mushy_hp = self.mushy_max_hp;
        self.mushy_max_mp += 4;
        self.mushy_mp = self.mushy_max_mp;
        self.xp += 80;
        Ok(
            "The three mushrooms fuse in a burst of spores. Mushy is now a Mushroom Teen! +80 XP"
                .into(),
        )
    }

    /// Buy one unit from the shop. Consumables stack; gear is one-time and
    /// applies its bonus immediately.
    pub fn buy(&mut self, def: &crate::data::ItemDef) -> Result<String, String> {
        if def.price <= 0 {
            return Err("Not for sale.".into());
        }
        if self.gp < def.price {
            return Err(format!("Need {} GP.", def.price));
        }
        if def.kind == "gear" {
            if self.owned.contains_key(&def.id) {
                return Err(format!("{} is already yours.", def.name));
            }
            self.gp -= def.price;
            self.owned.insert(def.id.clone(), true);
            self.atk += def.atk;
            self.defense += def.defense;
            Ok(format!("Equipped {}.", def.name))
        } else {
            self.gp -= def.price;
            *self.inventory.entry(def.id.clone()).or_insert(0) += 1;
            Ok(format!("Bought {}.", def.name))
        }
    }
}

fn hash(x: i32, y: i32) -> u32 {
    let mut h = (x as u32).wrapping_mul(374_761_393) ^ (y as u32).wrapping_mul(668_265_263);
    h ^= h >> 13;
    h = h.wrapping_mul(1_274_126_177);
    h ^ (h >> 16)
}

pub struct StreetView<'a> {
    pub camera_x: i32,
    pub facing: &'a str,
    pub step: u8,
    pub blink: bool,
    pub prompt: Option<String>,
}

fn put_sprite(
    canvas: &mut Canvas,
    data: &Data,
    x: i32,
    feet: i32,
    art: &[String],
    mask: &[String],
    fallback: (u8, u8, u8),
    blink: bool,
) {
    if art.is_empty() {
        return;
    }
    let width = art.iter().map(|r| r.chars().count()).max().unwrap_or(0) as i32;
    let mut rows: Vec<String> = art.to_vec();
    if blink {
        for row in &mut rows {
            *row = row.replace('◎', "·");
        }
    }
    let y = feet - (rows.len() as i32 - 1);
    canvas.sprite(x - width / 2, y, &rows, mask, &data.colors, fallback);
}

/// Draw the whole street. `camera` comes from the view so it can ease.
pub fn draw_street(canvas: &mut Canvas, data: &Data, player: &Player, view: &StreetView) {
    canvas.clear();
    let camera = view.camera_x.clamp(0, WORLD_W - SCREEN_W);
    let horizon = depth::horizon(player.row);
    let house_bottom = horizon + 6;
    let road_top = (house_bottom + 7).min(24);
    let feet = (road_top - 1).min(24);

    // Sky: a few clouds sliding at half camera speed.
    for (i, wx) in [12, 108, 204, 300, 396, 492, 588, 684].iter().enumerate() {
        let sx = wx - camera / 2;
        if sx > -20 && sx < SCREEN_W {
            let id = if i % 2 == 0 {
                "cloud_small_1"
            } else {
                "cloud_small_2"
            };
            if let Some(cloud) = data.obj(id) {
                canvas.sprite(
                    sx,
                    1 + (i as i32 % 2),
                    &cloud.art,
                    &cloud.mask,
                    &data.colors,
                    WHITE,
                );
            }
        }
    }

    // Treeline behind the houses.
    if let Some(tree) = data.obj("tree_large") {
        let mut wx = 24;
        while wx < WORLD_W {
            let sx = wx - camera;
            if sx > -14 && sx < SCREEN_W {
                canvas.sprite(
                    sx,
                    house_bottom - 9,
                    &tree.art,
                    &tree.mask,
                    &data.colors,
                    GREEN,
                );
            }
            wx += 36;
        }
    }

    // Houses across the whole avenue; culled by camera and by avenue row.
    // The doors that matter (shop 58, temple 94, Mushy 130) live on Ave A, so
    // their houses must be on row 55; the roaming area is on Ave B.
    if let Some(house) = data.obj("house") {
        let mut wx = 10;
        while wx < WORLD_W {
            let avenue_row = match wx {
                46 | 82 | 118 => 55,
                190 => 75,
                _ => 15,
            };
            let sx = wx - camera;
            if sx > -26 && sx < SCREEN_W && (avenue_row - player.row).abs() <= 20 {
                canvas.sprite(
                    sx,
                    house_bottom - 10,
                    &house.art,
                    &house.mask,
                    &data.colors,
                    BROWN,
                );
                canvas.put(sx + 12, house_bottom - 3, '◎', (240, 200, 120));
            }
            wx += 36;
        }
    }

    // Ground texture and road, all relative to the depth horizon.
    for y in house_bottom..SCREEN_H {
        for x in 0..SCREEN_W {
            let wx = x + camera;
            let h = hash(wx / 2, y);
            if h % 13 == 0 {
                canvas.put(x, y, '~', (78, 140, 78));
            } else if h % 41 == 0 {
                canvas.put(x, y, '·', (120, 180, 120));
            } else {
                canvas.put(x, y, '·', (42, 74, 42));
            }
        }
    }
    let road_bottom = (road_top + 3).min(27);
    for y in road_top..=road_bottom {
        for x in 0..SCREEN_W {
            let wx = x + camera;
            let h = hash(wx, y);
            canvas.put(x, y, if h % 17 == 0 { '·' } else { '░' }, (86, 74, 58));
        }
    }
    if road_top < SCREEN_H {
        canvas.hline(0, road_top, SCREEN_W, '─', (120, 100, 78));
    }
    if road_bottom < SCREEN_H {
        canvas.hline(0, road_bottom, SCREEN_W, '─', (120, 100, 78));
    }

    // Foreground flowers by the house line.
    if let Some(bush) = data.obj("flower_box_small") {
        let mut wx = 20;
        while wx < WORLD_W {
            let sx = wx - camera;
            if sx > -8 && sx < SCREEN_W {
                canvas.sprite(
                    sx,
                    house_bottom - 1,
                    &bush.art,
                    &bush.mask,
                    &data.colors,
                    GREEN,
                );
            }
            wx += 36;
        }
    }

    // Mushy waits by the door, using the same art as battle.
    let form = if player.mushy_evolved {
        "mushroom_teen"
    } else {
        "mushroom_baby"
    };
    if let Some(mushy) = data.opponent(form) {
        let frame = match view.step {
            1 => "a",
            2 => "b",
            _ => "primary",
        };
        let (art, mask) = match mushy.variants.get(frame) {
            Some(s) => (&s.art, &s.mask),
            None => (&mushy.art, &mushy.mask),
        };
        put_sprite(
            canvas,
            data,
            DOOR_X - 14 - camera,
            feet,
            art,
            mask,
            WHITE,
            false,
        );
    }

    // Player avatar, data-driven with facings and step frames.
    if let Some(avatar) = data
        .avatar(&player.avatar)
        .or_else(|| data.avatars.values().next())
    {
        let sprite = avatar.pose(view.facing, view.step);
        put_sprite(
            canvas,
            data,
            player.x - camera,
            feet,
            &sprite.art,
            &sprite.mask,
            WHITE,
            view.blink,
        );
    }

    // Address readout from depth.
    let addr = format!("[ {} ]", address(player.row));
    canvas.text_center(0, &addr, YELLOW);

    if let Some(prompt) = &view.prompt {
        canvas.text_center(27, prompt, BRIGHT_GREEN);
    }

    // HUD.
    canvas.text(
        1,
        28,
        &format!(
            "HP {}/{}  MP {}/{}  GP {}  XP {}",
            player.hp, player.max_hp, player.mp, player.max_mp, player.gp, player.xp
        ),
        WHITE,
    );
    let hint = if player.stat_points > 0 {
        "arrows move   A confirm   M journal   P points   Q quit"
    } else {
        "arrows move   A confirm   S back   M journal   Q quit"
    };
    canvas.text(1, 29, hint, DIM);
    let weapon = match player.weapon.as_str() {
        "staff" => " · Staff",
        "club" => " · Club",
        _ => "",
    };
    let lvl = format!("Lv{} {}{}", player.level, player.name, weapon);
    canvas.text(SCREEN_W - lvl.chars().count() as i32 - 1, 28, &lvl, CYAN);
}

pub fn draw_dialog(canvas: &mut Canvas, dialog: &Dialog) {
    let w = 72;
    let h = 12;
    let x = (SCREEN_W - w) / 2;
    let y = 15;
    canvas.frame(x, y, w, h, &dialog.title, BORDER);
    if let Some(lines) = dialog.pages.get(dialog.page) {
        for (i, line) in lines.iter().enumerate() {
            canvas.text(x + 2, y + 1 + i as i32, line, WHITE);
        }
    }
    let hint = if dialog.at_end() {
        "[ A / Continue ]"
    } else {
        "[ A / Next    S / Skip ]"
    };
    canvas.text(
        x + (w - hint.chars().count() as i32) / 2,
        y + h - 2,
        hint,
        YELLOW,
    );
}

pub fn draw_choice(canvas: &mut Canvas, title: &str, text: &str, options: &[&str], cursor: usize) {
    let w = 66;
    let h = 13;
    let x = (SCREEN_W - w) / 2;
    let y = 14;
    canvas.frame(x, y, w, h, title, BORDER);
    let dialog = Dialog::new(title, text, (w - 4) as usize);
    if let Some(lines) = dialog.pages.first() {
        for (i, line) in lines.iter().enumerate() {
            canvas.text(x + 2, y + 1 + i as i32, line, WHITE);
        }
    }
    for (i, option) in options.iter().enumerate() {
        let oy = y + h - 5 + i as i32 * 2;
        let label = if i == cursor {
            format!("[ {} ]", option)
        } else {
            format!("  {}  ", option)
        };
        canvas.text(x + 4, oy, &label, if i == cursor { YELLOW } else { WHITE });
    }
}

pub fn draw_shop(canvas: &mut Canvas, data: &Data, player: &Player, cursor: usize, message: &str) {
    canvas.clear();
    let w = 88;
    let h = 24;
    let x = (SCREEN_W - w) / 2;
    let y = 3;
    canvas.frame(x, y, w, h, "General Store", BORDER);
    canvas.text(x + w - 18, y + 1, &format!("GP {}", player.gp), YELLOW);

    for (i, id) in SHOP_STOCK.iter().enumerate() {
        let Some(def) = data.item(id) else { continue };
        let row = y + 3 + i as i32;
        let owned = player.owned.contains_key(*id);
        let label = format!(
            "{:<18} {:>3} GP   {}",
            def.name,
            def.price,
            if def.kind == "gear" {
                format!("+{} ATK +{} DEF", def.atk, def.defense)
            } else {
                format!("+{} HP +{} MP", def.hp, def.mp)
            }
        );
        let color = if i == cursor {
            YELLOW
        } else if owned {
            DIM
        } else {
            WHITE
        };
        let prefix = if i == cursor { ">" } else { " " };
        canvas.text(x + 3, row, &format!("{}{}", prefix, label), color);
        if owned {
            canvas.text(x + w - 8, row, "owned", DIM);
        }
    }

    let selected = SHOP_STOCK.get(cursor).and_then(|id| data.item(id));
    let desc_y = y + 14;
    if let Some(def) = selected {
        let wrapped = Dialog::new("", &def.desc, (w - 6) as usize);
        if let Some(page) = wrapped.pages.first() {
            for (i, line) in page.iter().enumerate() {
                canvas.text(x + 3, desc_y + i as i32, line, DIM);
            }
        }
    }

    canvas.text(x + 3, y + h - 3, message, (232, 160, 120));
    canvas.text_center(y + h - 2, "[ A / Buy    S / Leave ]", DIM);
}

pub fn draw_levelup(
    canvas: &mut Canvas,
    data: &Data,
    player: &Player,
    cursor: usize,
    message: &str,
) {
    canvas.clear();
    let w = 60;
    let h = 18;
    let x = (SCREEN_W - w) / 2;
    let y = 5;
    let title = data
        .quest("island_01_quest_01b")
        .map(|q| q.title.clone())
        .unwrap_or_else(|| "Level Up".to_string());
    canvas.frame(x, y, w, h, &title, BORDER);
    canvas.text(
        x + 3,
        y + 2,
        &format!("Stat points: {}", player.stat_points),
        YELLOW,
    );

    let rows = [
        format!("HP    {}/{}", player.hp, player.max_hp),
        format!("MP    {}/{}", player.mp, player.max_mp),
        format!("ATK   {}", player.atk),
        format!("DEF   {}", player.defense),
    ];
    for (i, row) in rows.iter().enumerate() {
        let ry = y + 4 + i as i32 * 2;
        if i == cursor {
            canvas.text(x + 4, ry, &format!("> {}", row), YELLOW);
        } else {
            canvas.text(x + 4, ry, &format!("  {}", row), WHITE);
        }
        let gain = if i < 2 { "+2" } else { "+1" };
        canvas.text(x + 30, ry, gain, DIM);
    }

    canvas.text(x + 3, y + h - 4, message, (232, 160, 120));
    canvas.text_center(y + h - 2, "[ A / Spend    S / Close ]", DIM);
}

pub fn draw_journal(canvas: &mut Canvas, data: &Data, player: &Player) {
    canvas.clear();
    let w = 86;
    let h = 24;
    let x = (SCREEN_W - w) / 2;
    let y = 3;
    canvas.frame(x, y, w, h, "Journal", BORDER);

    let weapon = match player.weapon.as_str() {
        "staff" => "Mycostaff",
        "club" => "Mycoclub",
        _ => "none",
    };
    let lines = [
        format!("Name     {}", player.name),
        format!("Level    {}", player.level),
        format!("HP       {}/{}", player.hp, player.max_hp),
        format!("MP       {}/{}", player.mp, player.max_mp),
        format!("ATK      {}", player.atk),
        format!("DEF      {}", player.defense),
        format!("GP       {}", player.gp),
        format!("XP       {}", player.xp),
        format!("Weapon   {}", weapon),
        format!(
            "Mushy    {}/{} HP ({})",
            player.mushy_hp,
            player.mushy_max_hp,
            if player.mushy_evolved { "Teen" } else { "Baby" }
        ),
        format!("Points   {}", player.stat_points),
        format!("Shrooms  {}/2", player.recruits),
    ];
    for (i, line) in lines.iter().enumerate() {
        canvas.text(x + 3, y + 2 + i as i32, line, WHITE);
    }

    let (quest_title, quest_status) = data
        .quest("island_01_quest_00")
        .map(|q| {
            (
                q.title.clone(),
                if player.quest_done {
                    q.summary_complete.clone()
                } else {
                    q.summary_active.clone()
                },
            )
        })
        .unwrap_or_else(|| ("No quest".to_string(), "Walk the avenue.".to_string()));
    canvas.text(x + 40, y + 2, "Quest", YELLOW);
    canvas.text(x + 40, y + 3, &format!("  {}", quest_title), WHITE);
    canvas.text(x + 40, y + 5, "Status", YELLOW);
    let wrapped = Dialog::new("", &quest_status, 36);
    if let Some(page) = wrapped.pages.first() {
        for (i, line) in page.iter().enumerate() {
            canvas.text(x + 42, y + 6 + i as i32, line, WHITE);
        }
    }

    canvas.text(x + 40, y + 13, "Items", YELLOW);
    let mut row = 0;
    for (id, qty) in &player.inventory {
        let name = data
            .item(id)
            .map(|d| d.name.clone())
            .unwrap_or_else(|| id.clone());
        canvas.text(x + 42, y + 14 + row, &format!("{} x{}", name, qty), WHITE);
        row += 1;
        if row >= 4 {
            break;
        }
    }
    if player.inventory.is_empty() {
        canvas.text(x + 42, y + 14, "(empty)", DIM);
    }

    canvas.text_center(y + h - 2, "[ S / Escape to close ]", DIM);
}

pub fn draw_title(canvas: &mut Canvas, data: &Data, has_save: bool, selection: usize) {
    canvas.clear();
    if let Some(logo) = data.obj("lokarta_logo") {
        let w = logo
            .art
            .iter()
            .map(|l| l.chars().count())
            .max()
            .unwrap_or(0) as i32;
        let x = (SCREEN_W - w) / 2;
        canvas.sprite(x, 5, &logo.art, &logo.mask, &data.colors, (120, 160, 240));
    }
    canvas.text_center(11, "Rust terminal slice", DIM);

    let entries = menu_entries(has_save);
    for (i, label) in entries.iter().enumerate() {
        let y = 16 + i as i32 * 2;
        let text = if i == selection {
            format!("[ {} ]", label)
        } else {
            format!("  {}  ", label)
        };
        canvas.text_center(y, &text, if i == selection { YELLOW } else { WHITE });
    }
    if has_save {
        canvas.text_center(23, "(Continue loads saves/rust-slot1.json)", DIM);
    }
    canvas.text_center(27, "arrows select   A confirm   Q quit", DIM);
}

pub fn menu_entries(has_save: bool) -> Vec<&'static str> {
    if has_save {
        vec!["Continue", "New Game", "Quit"]
    } else {
        vec!["New Game", "Quit"]
    }
}

pub fn draw_game_over(canvas: &mut Canvas, message: &str) {
    let w = 56;
    let h = 9;
    let x = (SCREEN_W - w) / 2;
    let y = 10;
    canvas.frame(x, y, w, h, "Defeat", RED);
    canvas.text_center(y + 2, message, WHITE);
    canvas.text_center(y + 4, "Your purse is lighter, but you live.", DIM);
    canvas.text_center(y + h - 2, "[ A / Return to Street ]", YELLOW);
}

pub fn draw_victory(canvas: &mut Canvas, title: &str, text: &str) {
    let w = 72;
    let h = 10;
    let x = (SCREEN_W - w) / 2;
    let y = 15;
    canvas.frame(x, y, w, h, title, BRIGHT_GREEN);
    let dialog = Dialog::new(title, text, (w - 4) as usize);
    if let Some(lines) = dialog.pages.first() {
        for (i, line) in lines.iter().enumerate() {
            canvas.text(x + 2, y + 1 + i as i32, line, WHITE);
        }
    }
    canvas.text_center(y + h - 2, "[ A / Continue ]", YELLOW);
}

/// Small helper used by the battle screen for consistent panel placement.
pub fn panel(
    canvas: &mut Canvas,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    title: &str,
    color: (u8, u8, u8),
) {
    canvas.frame(x, y, w, h, title, color);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::ItemDef;

    fn item(id: &str, kind: &str, price: i32, atk: i32, defense: i32) -> ItemDef {
        ItemDef {
            id: id.to_string(),
            name: id.to_string(),
            kind: kind.to_string(),
            hp: 0,
            mp: 0,
            atk,
            defense,
            price,
            desc: String::new(),
        }
    }

    #[test]
    fn gear_applies_once_and_costs_gold() {
        let mut p = Player::default();
        p.gp = 50;
        let sword = item("iron_sword", "gear", 25, 2, 0);
        assert!(p.buy(&sword).is_ok());
        assert_eq!(p.gp, 25);
        assert_eq!(p.atk, 7);
        assert!(p.buy(&sword).is_err(), "gear must not stack");
        assert_eq!(p.gp, 25);
    }

    #[test]
    fn consumables_stack() {
        let mut p = Player::default();
        p.gp = 10;
        let tea = item("mushroom_tea", "healing", 5, 0, 0);
        assert!(p.buy(&tea).is_ok());
        assert!(p.buy(&tea).is_ok());
        assert_eq!(p.inventory["mushroom_tea"], 4);
        assert_eq!(p.gp, 0);
    }

    #[test]
    fn spending_points_applies_stats() {
        let mut p = Player::default();
        p.stat_points = 3;
        let before = p.max_hp;
        assert!(p.spend_point(0).is_ok());
        assert_eq!(p.max_hp, before + 2);
        assert_eq!(p.stat_points, 2);
    }

    #[test]
    fn spending_the_last_point_completes_quest_01b() {
        let mut p = Player::default();
        p.stat_points = 1;
        p.xp = 40;
        let result = p.spend_point(2).unwrap();
        assert!(p.quest_01b_done);
        assert_eq!(p.xp, 90);
        assert_eq!(p.atk, 6);
        assert!(result.contains("Quest complete"));
    }

    #[test]
    fn fusion_requires_the_third_mushroom() {
        let mut p = Player::default();
        p.quest_01c_done = false;
        assert!(p.fuse_mushrooms().is_err());
        assert!(!p.mushy_evolved);
    }

    #[test]
    fn fusion_evolves_mushy_and_grants_specs() {
        let mut p = Player::default();
        p.quest_01c_done = true;
        let hp = p.mushy_max_hp;
        let xp = p.xp;
        assert!(p.fuse_mushrooms().is_ok());
        assert!(p.mushy_evolved && p.quest_01d_done);
        assert_eq!(p.mushy_max_hp, hp + 6);
        assert_eq!(p.mushy_hp, p.mushy_max_hp);
        assert_eq!(p.xp, xp + 80);
        assert!(p.fuse_mushrooms().is_err(), "cannot fuse twice");
    }

    #[test]
    fn recruiting_two_mushrooms_completes_01c() {
        let mut p = Player::default();
        p.quest_01c_started = true;
        assert_eq!(p.recruit_mushroom(), 1);
        assert!(!p.quest_01c_done);
        assert_eq!(p.recruit_mushroom(), 2);
        assert!(p.quest_01c_done);
        assert_eq!(p.xp, 50);
        assert_eq!(p.recruit_mushroom(), 2, "no third recruit");
    }

    #[test]
    fn recruiting_requires_the_quest() {
        let mut p = Player::default();
        assert_eq!(p.recruit_mushroom(), 0);
        assert!(!p.quest_01c_done);
    }

    #[test]
    fn cannot_afford() {
        let mut p = Player::default();
        p.gp = 1;
        let tea = item("mushroom_tea", "healing", 5, 0, 0);
        assert!(p.buy(&tea).is_err());
        assert_eq!(p.gp, 1);
        assert!(!p.inventory.contains_key("mushroom_tea") || p.inventory["mushroom_tea"] == 2);
    }
}
