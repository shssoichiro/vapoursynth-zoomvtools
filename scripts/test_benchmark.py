import subprocess
import unittest
from pathlib import Path
from tempfile import TemporaryDirectory
from unittest.mock import patch

from scripts import benchmark


class EnsureY4mSourceTests(unittest.TestCase):
    def test_returns_existing_y4m_without_running_ffmpeg(self) -> None:
        with TemporaryDirectory() as tmpdir:
            mkv_path = Path(tmpdir) / "flower_8bit.mkv"
            y4m_path = Path(tmpdir) / "flower_8bit.y4m"
            mkv_path.write_bytes(b"mkv")
            y4m_path.write_bytes(b"y4m")

            with patch("scripts.benchmark.subprocess.run") as run_mock:
                resolved = benchmark.ensure_y4m_source(mkv_path)

            self.assertEqual(resolved, y4m_path.resolve())
            run_mock.assert_not_called()

    def test_creates_missing_y4m_with_ffmpeg(self) -> None:
        with TemporaryDirectory() as tmpdir:
            mkv_path = Path(tmpdir) / "flower_10bit.mkv"
            mkv_path.write_bytes(b"mkv")
            expected_y4m = Path(tmpdir) / "flower_10bit.y4m"

            def create_output(command: list[str], check: bool) -> None:
                self.assertTrue(check)
                Path(command[-1]).write_bytes(b"y4m")

            with patch(
                "scripts.benchmark.subprocess.run", side_effect=create_output
            ) as run_mock:
                resolved = benchmark.ensure_y4m_source(mkv_path)

            self.assertEqual(resolved, expected_y4m.resolve())
            run_mock.assert_called_once_with(
                [
                    "ffmpeg",
                    "-i",
                    str(mkv_path.resolve()),
                    "-strict",
                    "-1",
                    str(expected_y4m.resolve()),
                ],
                check=True,
            )

    def test_exits_when_ffmpeg_conversion_fails(self) -> None:
        with TemporaryDirectory() as tmpdir:
            mkv_path = Path(tmpdir) / "flower_8bit.mkv"
            mkv_path.write_bytes(b"mkv")

            with patch(
                "scripts.benchmark.subprocess.run",
                side_effect=subprocess.CalledProcessError(1, ["ffmpeg"]),
            ):
                with self.assertRaises(SystemExit) as error:
                    benchmark.ensure_y4m_source(mkv_path)

            self.assertEqual(error.exception.code, 1)

    def test_generated_script_uses_provided_source_path(self) -> None:
        script = benchmark.generate_super_script("/tmp/flower_8bit.y4m", {})

        self.assertIn('core.ffms2.Source(source="/tmp/flower_8bit.y4m")', script)
        self.assertNotIn("flower_8bit.mkv", script)


if __name__ == "__main__":
    unittest.main()
