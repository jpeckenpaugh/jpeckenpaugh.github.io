//! Lokarta — Rust terminal slice.
//!
//! Flow: title → new game / continue → street → knock on Mushy's door →
//! dialog → baby-crow battle → reward → back to the street. Progress is saved
//! to `saves/rust-slot1.json` using the same shape as the Python save model.
//!
//! Run it:
//!     cd rust && cargo run
//!
//! This is `std` Rust on purpose. `no_std` cannot do terminal I/O (raw mode,
//! stdin events) without a platform layer, and that layer is the whole point of
//! a terminal build. The data/logic modules can move to `no_std + alloc` later
//! if the browser build wants it.

mod actors;
mod battle;
mod canvas;
mod data;
mod depth;
mod frame;
mod ground;
mod horizon;
mod houses;
mod hud;
mod props;
mod scene;
mod sky;
mod throw;
mod world;

use std::io::{stdout, Write};
use std::time::{Duration, Instant};

use crossterm::cursor::{Hide, MoveTo, Show};
use crossterm::event::{self, Event, KeyCode, KeyEventKind};
use crossterm::style::Print;
use crossterm::terminal::{
    disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen,
};
use crossterm::{execute, queue};

use battle::{draw_battle, draw_defeat_overlay, draw_victory_overlay, Battle, Phase};
use canvas::Canvas;
use data::Data;
use world::{
    address, clamp_player_x, draw_choice, draw_dialog, draw_game_over, draw_journal, draw_levelup,
    draw_shop, draw_street, draw_title, draw_victory, menu_entries, Dialog, Player, StreetView,
    SCREEN_H, SCREEN_W, SHOP_STOCK, WORLD_W,
};

enum AfterDialog {
    Battle {
        opponent: String,
        count: usize,
        tag: &'static str,
    },
    WeaponChoice,
    Fuse,
    Done,
}

enum State {
    Title { selection: usize },
    Street,
    Dialog { dialog: Dialog, after: AfterDialog },
    Battle { battle: Battle },
    WeaponChoice { cursor: usize },
    Shop { cursor: usize, message: String },
    LevelUp { cursor: usize, message: String },
    Journal,
    Victory { gp: i32, xp: i32 },
    Defeat,
}

struct TerminalGuard;

impl Drop for TerminalGuard {
    fn drop(&mut self) {
        let _ = disable_raw_mode();
        let _ = execute!(stdout(), LeaveAlternateScreen, Show);
    }
}

fn camera_target(player: &Player) -> f32 {
    (player.x as f32 - SCREEN_W as f32 / 2.0).clamp(0.0, (WORLD_W - SCREEN_W) as f32)
}

fn main() -> std::io::Result<()> {
    let data = match Data::load() {
        Ok(d) => d,
        Err(e) => {
            eprintln!("{e}");
            std::process::exit(1);
        }
    };

    enable_raw_mode()?;
    let mut out = stdout();
    execute!(out, EnterAlternateScreen, Hide)?;
    let _guard = TerminalGuard;

    let save_path = data.save_path();
    let mut player = Player::load(&save_path).unwrap_or_default();
    let mut last_tag: &'static str = "quest";
    let mut state = State::Title { selection: 0 };
    let mut canvas = Canvas::new(SCREEN_W, SCREEN_H);
    let mut dirty = true;
    let mut camera_x = camera_target(&player);
    let mut facing: &'static str = "front";
    let mut step: u8 = 0;
    let mut moving_until = Instant::now();
    let mut next_step = Instant::now();
    let mut blink = false;
    let mut next_blink = Instant::now();
    let mut next_anim = Instant::now();

    loop {
        let has_save = save_path.exists();
        let now = Instant::now();

        // The street animates on the same 33 ms tick as the input poll.
        // Dialog/shop overlays keep drawing the street underneath, so they
        // advance the sky too.
        let animating = matches!(
            state,
            State::Street
                | State::Dialog { .. }
                | State::WeaponChoice { .. }
                | State::Victory { .. }
                | State::Defeat
        );
        if animating && now >= next_anim {
            dirty = true;
            next_anim = now + Duration::from_millis(33);
        }

        // Camera easing and sprite animation run on the poll timeout. Target the
        // view centre (as travel_v01 keeps the avatar near the middle), not a
        // left-of-centre offset.
        let target = camera_target(&player);
        if (camera_x - target).abs() > 0.01 {
            camera_x += (target - camera_x).clamp(-2.0, 2.0);
            dirty = true;
        }
        if now < moving_until {
            if now >= next_step {
                step = if step == 1 { 2 } else { 1 };
                next_step = now + Duration::from_millis(120);
                dirty = true;
            }
        } else if step != 0 {
            step = 0;
            dirty = true;
        }
        if now >= next_blink {
            blink = !blink;
            next_blink = now
                + if blink {
                    Duration::from_millis(130)
                } else {
                    Duration::from_secs(4)
                };
            dirty = true;
        }

        if dirty {
            let trigger = data.active_trigger(player.x, player.row);
            let prompt = trigger.map(|t| {
                let action = match t.kind.as_str() {
                    "roaming" => {
                        if player.quest_01d_done || player.roaming_done {
                            "Seek Crows".to_string()
                        } else {
                            "Investigate".to_string()
                        }
                    }
                    _ => t.prompt.clone(),
                };
                // Inline address, mirroring `[A Knock] #10 Ave A`.
                match &t.address {
                    Some(address) => format!("[ A / {} ] {}", action, address),
                    None => format!("[ A / {} ]", action),
                }
            });
            let view = StreetView {
                camera_x: camera_x.round() as i32,
                facing,
                step,
                blink,
                prompt,
            };
            let quiet = StreetView {
                camera_x: view.camera_x,
                facing,
                step,
                blink,
                prompt: None,
            };
            match &state {
                State::Title { selection } => draw_title(&mut canvas, &data, has_save, *selection),
                State::Street => draw_street(&mut canvas, &data, &player, &view),
                State::Dialog { dialog, .. } => {
                    draw_street(&mut canvas, &data, &player, &quiet);
                    draw_dialog(&mut canvas, dialog);
                }
                State::Battle { battle } => {
                    draw_battle(&mut canvas, &data, battle, &player);
                    if battle.phase == Phase::Victory {
                        draw_victory_overlay(&mut canvas, battle.reward_gp, battle.reward_xp);
                    } else if battle.phase == Phase::Defeat {
                        draw_defeat_overlay(&mut canvas);
                    }
                }
                State::LevelUp { cursor, message } => {
                    draw_levelup(&mut canvas, &data, &player, *cursor, message)
                }
                State::Shop { cursor, message } => {
                    draw_shop(&mut canvas, &data, &player, *cursor, message)
                }
                State::Journal => draw_journal(&mut canvas, &data, &player),
                State::WeaponChoice { cursor } => {
                    draw_street(&mut canvas, &data, &player, &quiet);
                    draw_choice(
                        &mut canvas,
                        "Choose a Weapon",
                        "Mushy offers two weapons. The Mycostaff deepens your mana and teaches Magic Spark. The Mycoclub is heavy, and hits far harder than a bare fist.",
                        &["Take the Mycostaff", "Take the Mycoclub"],
                        *cursor,
                    );
                }
                State::Victory { gp, xp } => {
                    draw_street(&mut canvas, &data, &player, &quiet);
                    let (title, summary) = if last_tag == "training" {
                        (
                            "Crows Routed",
                            "The crows scatter. Mushy, now a teen, towers over the street."
                                .to_string(),
                        )
                    } else if last_tag == "recruit" {
                        (
                            "Crows Routed",
                            format!(
                                "A mini mushroom peeks out, then follows you home. {}/2 recruited.",
                                player.recruits
                            ),
                        )
                    } else if last_tag == "roaming" {
                        (
                            "Crows Routed",
                            "The pair scatter over the rooftops. Ave B is quiet again.".to_string(),
                        )
                    } else {
                        (
                            "Quest Complete",
                            data.quest("island_01_quest_00")
                                .map(|q| q.summary_complete.clone())
                                .unwrap_or_else(|| "Quest complete.".to_string()),
                        )
                    };
                    draw_victory(
                        &mut canvas,
                        title,
                        &format!("{}  +{} GP  +{} XP", summary, gp, xp),
                    );
                }
                State::Defeat => {
                    draw_street(&mut canvas, &data, &player, &quiet);
                    draw_game_over(&mut canvas, "You wake up on the cobbles.");
                }
            }

            queue!(out, MoveTo(0, 0), Print(canvas.to_ansi()))?;
            out.flush()?;
            dirty = false;
        }

        if !event::poll(Duration::from_millis(33))? {
            continue;
        }
        dirty = true;
        let Event::Key(key) = event::read()? else {
            continue;
        };
        if key.kind != KeyEventKind::Press {
            continue;
        }
        match &mut state {
            State::Title { selection } => {
                let entries = menu_entries(has_save);
                match key.code {
                    KeyCode::Up | KeyCode::Char('w') => {
                        *selection = selection.saturating_sub(1);
                    }
                    KeyCode::Down | KeyCode::Char('s') => {
                        if *selection + 1 < entries.len() {
                            *selection += 1;
                        }
                    }
                    KeyCode::Enter | KeyCode::Char('a') => match entries[*selection] {
                        "Continue" => {
                            if let Some(p) = Player::load(&save_path) {
                                player = p;
                                camera_x = camera_target(&player);
                                state = State::Street;
                            }
                        }
                        "New Game" => {
                            player = Player::default();
                            camera_x = camera_target(&player);
                            if let Some(avatar) = data.avatar(&player.avatar) {
                                if !avatar.names.is_empty() {
                                    let nanos = std::time::SystemTime::now()
                                        .duration_since(std::time::UNIX_EPOCH)
                                        .map(|d| d.subsec_nanos() as usize)
                                        .unwrap_or(0);
                                    player.name = avatar.names[nanos % avatar.names.len()].clone();
                                }
                            }
                            let _ = player.write(&save_path);
                            let zh = address(55);
                            let text = format!(
                                "You step onto Main Street with 100 GP and a name: {}. Walk down the avenue (Down arrow) to {}; the crows have been raiding it. Mushy is waiting there.",
                                player.name, zh
                            );
                            state = State::Dialog {
                                dialog: Dialog::new("Main Street", &text, 60),
                                after: AfterDialog::Done,
                            };
                        }
                        _ => break,
                    },
                    KeyCode::Char('q') | KeyCode::Esc => break,
                    _ => {}
                }
            }
            State::Street => match key.code {
                KeyCode::Left | KeyCode::Char('h') => {
                    let target = clamp_player_x(player.x - 6, player.row);
                    if !actors::blocked(target, player.row) {
                        player.x = target;
                    }
                    facing = "left";
                    moving_until = Instant::now() + Duration::from_millis(320);
                }
                KeyCode::Right | KeyCode::Char('l') => {
                    let target = clamp_player_x(player.x + 6, player.row);
                    if !actors::blocked(target, player.row) {
                        player.x = target;
                    }
                    facing = "right";
                    moving_until = Instant::now() + Duration::from_millis(320);
                }
                KeyCode::Up => {
                    player.row = depth::step_up(player.row);
                    facing = "back";
                    moving_until = Instant::now() + Duration::from_millis(320);
                }
                KeyCode::Down => {
                    player.row = depth::step_down(player.row);
                    facing = "front";
                    moving_until = Instant::now() + Duration::from_millis(320);
                }
                KeyCode::Enter | KeyCode::Char('a') => {
                    let trigger = data
                        .active_trigger(player.x, player.row)
                        .map(|t| t.kind.clone());
                    if trigger.as_deref() == Some("rest") {
                        player.hp = player.max_hp;
                        player.mp = player.max_mp;
                        player.mushy_hp = player.mushy_max_hp;
                        player.mushy_mp = player.mushy_max_mp;
                        let _ = player.write(&save_path);
                        state = State::Dialog {
                            dialog: Dialog::new(
                                "Home",
                                "You bolt the door, put the kettle on, and sleep until the birds start. HP and MP restored.",
                                60,
                            ),
                            after: AfterDialog::Done,
                        };
                    } else if trigger.as_deref() == Some("shop") {
                        state = State::Shop {
                            cursor: 0,
                            message: String::new(),
                        };
                    } else if trigger.as_deref() == Some("temple") {
                        if player.quest_01d_done {
                            state = State::Dialog {
                                dialog: Dialog::new(
                                    "Temple",
                                    "The priestess smiles. \"Your little mushroom is already grown.\"",
                                    60,
                                ),
                                after: AfterDialog::Done,
                            };
                        } else if !player.quest_01c_done {
                            state = State::Dialog {
                                dialog: Dialog::new(
                                    "Temple",
                                    "The priestess looks at Mushy. \"Bring two more of his kind and I can fuse them.\"",
                                    60,
                                ),
                                after: AfterDialog::Done,
                            };
                        } else if let Some(q) = data.quest("island_01_quest_01d") {
                            state = State::Dialog {
                                dialog: Dialog::new(&q.title, &q.dialog.join("\n\n"), 60),
                                after: AfterDialog::Fuse,
                            };
                        } else {
                            state = State::Dialog {
                                dialog: Dialog::new(
                                    "Temple",
                                    "The priestess raises her hands over the three mushrooms.",
                                    60,
                                ),
                                after: AfterDialog::Fuse,
                            };
                        }
                    } else if trigger.as_deref() == Some("quest") {
                        let quest_id = data
                            .active_trigger(player.x, player.row)
                            .and_then(|t| t.quest.clone())
                            .unwrap_or_else(|| "island_01_quest_00".to_string());
                        let quest = data.quest(&quest_id);
                        if !player.quest_done {
                            let title = quest
                                .map(|q| q.title.clone())
                                .unwrap_or_else(|| "Mushy".to_string());
                            let body = quest
                                .map(|q| q.dialog.join("\n\n"))
                                .filter(|t| !t.is_empty())
                                .unwrap_or_else(|| {
                                    format!("You knock on {}. Mushy opens the door.", address(55))
                                });
                            state = State::Dialog {
                                dialog: Dialog::new(&title, &body, 60),
                                after: AfterDialog::WeaponChoice,
                            };
                        } else if !player.epilogue_done {
                            let epilogue = data
                                .quest("island_01_quest_01a")
                                .filter(|q| !q.dialog.is_empty());
                            if let Some(q) = epilogue {
                                player.epilogue_done = true;
                                if !player.quest_01b_done && player.stat_points == 0 {
                                    player.stat_points = 10;
                                }
                                let _ = player.write(&save_path);
                                state = State::Dialog {
                                    dialog: Dialog::new("Mushy", &q.dialog.join("\n\n"), 60),
                                    after: AfterDialog::Done,
                                };
                            } else {
                                let summary = quest
                                    .map(|q| q.summary_complete.clone())
                                    .unwrap_or_else(|| "Quest complete.".to_string());
                                state = State::Dialog {
                                    dialog: Dialog::new("Mushy", &summary, 60),
                                    after: AfterDialog::Done,
                                };
                            }
                        } else if player.quest_01b_done && !player.quest_01c_started {
                            player.quest_01c_started = true;
                            let _ = player.write(&save_path);
                            let dialog = data
                                .quest("island_01_quest_01c")
                                .filter(|q| !q.dialog.is_empty());
                            if let Some(q) = dialog {
                                state = State::Dialog {
                                    dialog: Dialog::new(&q.title, &q.dialog.join("\n\n"), 60),
                                    after: AfterDialog::Done,
                                };
                            } else {
                                state = State::Dialog {
                                    dialog: Dialog::new(
                                        "Mushy",
                                        "Find two more mini mushrooms in the crows' territory.",
                                        60,
                                    ),
                                    after: AfterDialog::Done,
                                };
                            }
                        } else {
                            let summary = quest
                                .map(|q| q.summary_complete.clone())
                                .unwrap_or_else(|| "Quest complete.".to_string());
                            let text = if player.quest_01c_done {
                                "Mushy leans out of the window. \"Three of us now. Go see the temple when you can.\"".to_string()
                            } else if player.quest_01c_started {
                                format!(
                                    "Mushy is counting mushrooms. {}/2 have joined so far.",
                                    player.recruits
                                )
                            } else {
                                format!("Mushy leans out of the window. \"{}\"", summary)
                            };
                            state = State::Dialog {
                                dialog: Dialog::new("Mushy", &text, 60),
                                after: AfterDialog::Done,
                            };
                        }
                    } else if trigger.as_deref() == Some("roaming")
                        && (!player.roaming_done
                            || (player.quest_01c_started && !player.quest_01c_done)
                            || player.quest_01d_done)
                    {
                        let (text, tag) = if player.quest_01d_done {
                            (
                                "A flock of crows has returned to Ave B. Good practice for the evolved Mushy.",
                                "training",
                            )
                        } else if player.roaming_done {
                            (
                                "The crows are back, and they have brought friends. A mini mushroom watches from the bushes.",
                                "recruit",
                            )
                        } else {
                            (
                                "Two young crows wheel over the east end of the avenue, jeering at the rooftops. They have not seen you yet.",
                                "roaming",
                            )
                        };
                        state = State::Dialog {
                            dialog: Dialog::new("Ave B", text, 60),
                            after: AfterDialog::Battle {
                                opponent: "baby_crow".to_string(),
                                count: 2,
                                tag,
                            },
                        };
                    }
                }
                KeyCode::Char('t') => {
                    if player.pebbles > 0 && throw::try_throw(player.x, facing, player.row) {
                        player.pebbles -= 1;
                    }
                }
                KeyCode::Char('m') => state = State::Journal,
                KeyCode::Char('p') => {
                    state = State::LevelUp {
                        cursor: 0,
                        message: String::new(),
                    }
                }
                KeyCode::Char('s') => {}
                KeyCode::Char('q') | KeyCode::Esc => {
                    let _ = player.write(&save_path);
                    break;
                }
                _ => {}
            },
            State::Dialog { dialog, after } => match key.code {
                KeyCode::Enter | KeyCode::Char('a') => {
                    if dialog.at_end() {
                        match after {
                            AfterDialog::Battle {
                                opponent,
                                count,
                                tag,
                            } => {
                                let quest = data.quest("island_01_quest_00");
                                let mut battle = Battle::new(&data, opponent, *count, &player);
                                let (gp, xp) = if *tag == "quest" {
                                    quest
                                        .map(|q| (q.reward_gp, q.reward_xp))
                                        .unwrap_or((25, 40))
                                } else if *tag == "training" {
                                    (15, 20)
                                } else {
                                    (30, 50)
                                };
                                battle.reward_gp = gp;
                                battle.reward_xp = xp;
                                battle.mark_quest = *tag == "quest";
                                last_tag = tag;
                                state = State::Battle { battle };
                            }
                            AfterDialog::WeaponChoice => state = State::WeaponChoice { cursor: 0 },
                            AfterDialog::Fuse => {
                                let text = match player.fuse_mushrooms() {
                                    Ok(text) => {
                                        let _ = player.write(&save_path);
                                        text
                                    }
                                    Err(text) => text,
                                };
                                state = State::Dialog {
                                    dialog: Dialog::new("Fusion", &text, 60),
                                    after: AfterDialog::Done,
                                };
                            }
                            AfterDialog::Done => state = State::Street,
                        }
                    } else {
                        dialog.advance();
                    }
                }
                KeyCode::Char('s') => {
                    dialog.page = dialog.pages.len().saturating_sub(1);
                }
                KeyCode::Esc => state = State::Street,
                _ => {}
            },
            State::Battle { battle } => match key.code {
                KeyCode::Up => battle.move_cursor(-1),
                KeyCode::Down => battle.move_cursor(1),
                KeyCode::Left | KeyCode::Char('h') => battle.move_target(-1),
                KeyCode::Right | KeyCode::Char('l') => battle.move_target(1),
                KeyCode::Enter | KeyCode::Char('a') => {
                    if battle.phase == Phase::Player {
                        battle.confirm(&mut player);
                        player.mushy_hp = battle.mushy_hp;
                        player.mushy_mp = battle.mushy_mp;
                        if battle.phase == Phase::Victory {
                            let gp = battle.reward_gp;
                            let xp = battle.reward_xp;
                            if last_tag == "roaming" {
                                player.roaming_done = true;
                                player.beba = true;
                            } else if last_tag == "recruit" {
                                player.recruit_mushroom();
                            }
                            let _ = player.write(&save_path);
                            state = State::Victory { gp, xp };
                        } else if battle.phase == Phase::Defeat {
                            state = State::Defeat;
                        } else if battle.phase == Phase::Fled {
                            let _ = player.write(&save_path);
                            state = State::Street;
                        }
                    }
                }
                KeyCode::Char('s') | KeyCode::Esc => battle.cancel(),
                _ => {}
            },
            State::WeaponChoice { cursor } => match key.code {
                KeyCode::Up | KeyCode::Down => {
                    *cursor = 1 - *cursor;
                }
                KeyCode::Enter | KeyCode::Char('a') => {
                    if *cursor == 0 {
                        player.weapon = "staff".to_string();
                        player.max_mp += 10;
                        player.mp = player.max_mp;
                    } else {
                        player.weapon = "club".to_string();
                        player.atk += 5;
                    }
                    let _ = player.write(&save_path);
                    let quest = data.quest("island_01_quest_00");
                    let opponent = quest
                        .map(|q| q.opponent.clone())
                        .unwrap_or_else(|| "baby_crow".to_string());
                    let count = quest.map(|q| q.count).unwrap_or(1);
                    let mut battle = Battle::new(&data, &opponent, count, &player);
                    battle.reward_gp = quest.map(|q| q.reward_gp).unwrap_or(25);
                    battle.reward_xp = quest.map(|q| q.reward_xp).unwrap_or(40);
                    battle.mark_quest = true;
                    last_tag = "quest";
                    state = State::Battle { battle };
                }
                KeyCode::Esc => state = State::Street,
                _ => {}
            },
            State::LevelUp { cursor, message } => match key.code {
                KeyCode::Up => *cursor = cursor.saturating_sub(1),
                KeyCode::Down => {
                    if *cursor + 1 < 4 {
                        *cursor += 1;
                    }
                }
                KeyCode::Enter | KeyCode::Char('a') => match player.spend_point(*cursor) {
                    Ok(text) => {
                        *message = text;
                        let _ = player.write(&save_path);
                    }
                    Err(text) => *message = text,
                },
                KeyCode::Char('s') | KeyCode::Esc => state = State::Street,
                _ => {}
            },
            State::Shop { cursor, message } => match key.code {
                KeyCode::Up => *cursor = cursor.saturating_sub(1),
                KeyCode::Down => {
                    if *cursor + 1 < SHOP_STOCK.len() {
                        *cursor += 1;
                    }
                }
                KeyCode::Enter | KeyCode::Char('a') => {
                    let id = SHOP_STOCK[*cursor];
                    if let Some(def) = data.item(id) {
                        match player.buy(def) {
                            Ok(text) => {
                                *message = text;
                                let _ = player.write(&save_path);
                            }
                            Err(text) => *message = text,
                        }
                    }
                }
                KeyCode::Char('s') | KeyCode::Esc => state = State::Street,
                _ => {}
            },
            State::Journal => {
                if matches!(
                    key.code,
                    KeyCode::Char('s') | KeyCode::Esc | KeyCode::Char('m')
                ) {
                    state = State::Street;
                } else if matches!(key.code, KeyCode::Char('q')) {
                    break;
                }
            }
            State::Victory { .. } => {
                if matches!(
                    key.code,
                    KeyCode::Enter | KeyCode::Char('a') | KeyCode::Char(' ')
                ) {
                    state = State::Street;
                } else if matches!(key.code, KeyCode::Char('q')) {
                    break;
                }
            }
            State::Defeat => {
                if matches!(
                    key.code,
                    KeyCode::Enter | KeyCode::Char('a') | KeyCode::Char(' ')
                ) {
                    player.hp = (player.max_hp / 2).max(1);
                    player.gp = (player.gp - 10).max(0);
                    player.x = 20;
                    let _ = player.write(&save_path);
                    state = State::Street;
                }
            }
        }
    }

    let _ = player.write(&save_path);
    Ok(())
}
