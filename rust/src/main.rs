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

mod battle;
mod canvas;
mod data;
mod world;

use std::io::{stdout, Write};
use std::time::Duration;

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
    address, draw_dialog, draw_game_over, draw_street, draw_title, draw_victory, menu_entries,
    near_door, Dialog, Player, SCREEN_H, SCREEN_W,
};

enum AfterDialog {
    StartBattle,
    Done,
}

enum State {
    Title { selection: usize },
    Street,
    Dialog { dialog: Dialog, after: AfterDialog },
    Battle { battle: Battle },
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
    let mut state = State::Title { selection: 0 };
    let mut canvas = Canvas::new(SCREEN_W, SCREEN_H);
    let mut dirty = true;

    loop {
        let has_save = save_path.exists();

        if dirty {
            match &state {
                State::Title { selection } => draw_title(&mut canvas, &data, has_save, *selection),
                State::Street => draw_street(&mut canvas, &data, &player),
                State::Dialog { dialog, .. } => {
                    draw_street(&mut canvas, &data, &player);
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
                State::Victory { gp, xp } => {
                    draw_street(&mut canvas, &data, &player);
                    draw_victory(&mut canvas, "Quest Complete", &format!("The crows are gone. Mushy presses {} GP into your hand and you pocket {} XP.", gp, xp));
                }
                State::Defeat => {
                    draw_street(&mut canvas, &data, &player);
                    draw_game_over(&mut canvas, "You wake up on the cobbles.");
                }
            }

            queue!(out, MoveTo(0, 0), Print(canvas.to_ansi()))?;
            out.flush()?;
            dirty = false;
        }

        if !event::poll(Duration::from_millis(50))? {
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
                                state = State::Street;
                            }
                        }
                        "New Game" => {
                            player = Player::default();
                            let _ = player.write(&save_path);
                            let zh = format!("#{} Ave A", 1 + (130 - 30) / 14);
                            let text = format!(
                                "You step onto Main Street with 100 GP and a name: {}. The crows have been raiding the avenue. Mushy is waiting at {}.",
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
                    player.x = (player.x - 4).max(0);
                }
                KeyCode::Right | KeyCode::Char('l') => {
                    player.x = (player.x + 4).min(238);
                }
                KeyCode::Enter | KeyCode::Char('a') => {
                    if near_door(player.x) && !player.quest_done {
                        let text = format!(
                            "You knock on {}. Mushy opens the door around the vials cooling in the window. \"Hey you! Crow war is on. I could use a kind human with a magic staff.\"\n\nMushy presses the Mycostaff into your hands. \"Magic Spark. Three charges. Make them count.\"",
                            address(130)
                        );
                        state = State::Dialog {
                            dialog: Dialog::new("Mushy", &text, 60),
                            after: AfterDialog::StartBattle,
                        };
                    } else if near_door(player.x) {
                        let text = "Mushy leans out of the window. \"The crows are gone. For now. Come back when you have a few levels.\"";
                        state = State::Dialog {
                            dialog: Dialog::new("Mushy", text, 60),
                            after: AfterDialog::Done,
                        };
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
                            AfterDialog::StartBattle => {
                                state = State::Battle {
                                    battle: Battle::new(&data, 2),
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
                KeyCode::Up | KeyCode::Char('w') => battle.cursor = battle.cursor.saturating_sub(1),
                KeyCode::Down | KeyCode::Char('s') => {
                    if battle.cursor + 1 < Battle::actions().len() {
                        battle.cursor += 1;
                    }
                }
                KeyCode::Enter | KeyCode::Char('a') => {
                    if battle.phase == Phase::Player {
                        let action = battle.cursor;
                        battle.act(action, &mut player);
                        if battle.phase == Phase::Victory {
                            let gp = battle.reward_gp;
                            let xp = battle.reward_xp;
                            let _ = player.write(&save_path);
                            state = State::Victory { gp, xp };
                        } else if battle.phase == Phase::Defeat {
                            state = State::Defeat;
                        }
                    }
                }
                KeyCode::Esc => state = State::Street,
                _ => {}
            },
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
                    let _ = player.write(&save_path);
                    state = State::Street;
                }
            }
        }
    }

    let _ = player.write(&save_path);
    Ok(())
}
