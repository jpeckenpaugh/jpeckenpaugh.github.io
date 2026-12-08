import unittest

from app.session import GameSession, Player


class TestSession(unittest.TestCase):
    def test_player_defaults(self) -> None:
        player = Player()
        self.assertEqual(player.name, "Hero")
        self.assertEqual(player.level, 1)
        self.assertEqual(player.hp, 20)
        self.assertEqual(player.max_hp, 20)
        self.assertEqual(player.gold, 0)

    def test_game_session_with_message(self) -> None:
        session = GameSession(player=Player())
        self.assertEqual(session.current_scene_id, "title")
        session.with_message("Saved game")
        self.assertEqual(session.last_message, "Saved game")
        session.with_message(None)
        self.assertEqual(session.last_message, "")


if __name__ == "__main__":
    unittest.main()
