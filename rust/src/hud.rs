//! The street HUD band.
//!
//! Rows 27–29 are opaque: the ground/scatter is cleared before the prompt,
//! stats, and control hint are drawn. The top line keeps the centered address
//! while a compact objective summary sits on the left.

use crate::canvas::{Canvas, CYAN, DIM, WHITE, YELLOW};
use crate::data::Data;
use crate::world::{address, Player, StreetView, SCREEN_W};

const OBJECTIVE_MAX: usize = 72;

pub fn draw(canvas: &mut Canvas, data: &Data, player: &Player, view: &StreetView) {
    // Keep road texture from showing behind the HUD.
    canvas.fill(0, 27, SCREEN_W, 3, ' ', DIM);

    let addr = format!("[ {} ]", address(player.row));
    let addr_start = (SCREEN_W - addr.chars().count() as i32) / 2;
    canvas.text_center(0, &addr, YELLOW);

    // Leave the centered address readable: the objective can use the space to
    // its left (and is still capped at the requested ~72 columns).
    let objective = objective_text(data, player);
    let room = (addr_start - 3).max(8) as usize;
    let line = fit(&objective, room.min(OBJECTIVE_MAX));
    canvas.fill(
        0,
        0,
        (line.chars().count() as i32 + 1).min(SCREEN_W),
        1,
        ' ',
        DIM,
    );
    canvas.text(1, 0, &line, DIM);

    if let Some(prompt) = &view.prompt {
        canvas.text_center(27, prompt, crate::canvas::BRIGHT_GREEN);
    }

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

fn objective_text(data: &Data, player: &Player) -> String {
    let summary = data
        .quest("island_01_quest_00")
        .map(|q| {
            if player.quest_done {
                q.summary_complete.clone()
            } else {
                q.summary_active.clone()
            }
        })
        .unwrap_or_else(|| "Explore the avenue.".to_string());
    format!("Objective: {}", summary)
}

fn fit(text: &str, max: usize) -> String {
    text.chars().take(max).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn objective_fit_is_char_safe_and_bounded() {
        let text = "Objective: 日本語のクエスト";
        assert_eq!(fit(text, 12).chars().count(), 12);
        assert_eq!(fit("short", 20), "short");
    }

    #[test]
    fn objective_switches_when_quest_00_completes() {
        let data = Data::load().expect("assets");
        let mut player = Player::default();
        let active = objective_text(&data, &player);
        player.quest_done = true;
        let complete = objective_text(&data, &player);
        assert_ne!(active, complete);
        assert!(active.contains("Choose a weapon"));
        assert!(complete.contains("complete"));
    }
}
