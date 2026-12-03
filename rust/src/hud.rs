//! The street HUD band.
//!
//! Composition follows `travel_v01`: objective top-left, pebble/throw/time
//! readouts top-right, the prompt above the stats band, and the control legend
//! on the last row. Rows 27–29 are opaque so ground texture never shows behind
//! the HUD. The pebble and throw lines report real throw-machine state.

use crate::canvas::{Canvas, CYAN, DIM, WHITE};
use crate::data::Data;
use crate::frame::FrameContext;
use crate::throw;
use crate::world::{Player, StreetView, SCREEN_W};

const OBJECTIVE_MAX: usize = 72;
const PEBBLE_COLOR: (u8, u8, u8) = (235, 220, 170);
const THROW_COLOR: (u8, u8, u8) = (205, 205, 255);
const TIME_COLOR: (u8, u8, u8) = (200, 235, 200);

pub fn draw(
    canvas: &mut Canvas,
    data: &Data,
    player: &Player,
    view: &StreetView,
    ctx: &FrameContext,
) {
    // Keep road texture from showing behind the HUD.
    canvas.fill(0, 27, SCREEN_W, 3, ' ', DIM);

    let objective = objective_text(data, player);
    let line = fit(&objective, OBJECTIVE_MAX);
    canvas.fill(
        0,
        0,
        (line.chars().count() as i32 + 1).min(SCREEN_W),
        1,
        ' ',
        DIM,
    );
    canvas.text(1, 0, &line, DIM);

    // Right-aligned status block, rows 1–3 as in travel_v01.
    let pebbles = format!("Pebbles: {}", player.pebbles.max(0));
    canvas.text(
        SCREEN_W - pebbles.chars().count() as i32 - 1,
        1,
        &pebbles,
        PEBBLE_COLOR,
    );
    let cooldown = throw::cooldown();
    let throw_line = if cooldown <= 0.0 {
        "Throw: ready".to_string()
    } else {
        format!("Throw: {:.1}s", cooldown)
    };
    canvas.text(
        SCREEN_W - throw_line.chars().count() as i32 - 1,
        2,
        &throw_line,
        THROW_COLOR,
    );
    let total = ctx.time.max(0.0) as u32;
    let time_line = format!("Time: {:02}:{:02}", total / 60, total % 60);
    canvas.text(
        SCREEN_W - time_line.chars().count() as i32 - 1,
        3,
        &time_line,
        TIME_COLOR,
    );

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
        "arrows move   A confirm   T throw   M journal   P points   Q quit"
    } else {
        "arrows move   A confirm   T throw   S back   M journal   Q quit"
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
