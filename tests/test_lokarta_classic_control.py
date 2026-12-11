import shutil
import subprocess
import unittest
from pathlib import Path


ROOT = Path(__file__).resolve().parents[1]
JS_TEST = ROOT / "docs" / "tests" / "test_lokarta_classic_control.mjs"


class TestLokartaClassicControl(unittest.TestCase):
    def test_javascript_smoke_tests(self) -> None:
        node = shutil.which("node")
        if not node:
            self.skipTest("node is not installed")
        result = subprocess.run(
            [node, "--test", str(JS_TEST)],
            capture_output=True,
            text=True,
            check=False,
        )
        self.assertEqual(result.returncode, 0, result.stdout + result.stderr)


if __name__ == "__main__":
    unittest.main()
