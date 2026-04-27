import unittest
from pathlib import Path
from tempfile import TemporaryDirectory
from unittest.mock import patch

from scripts import simd_compare


class SimdCompareTests(unittest.TestCase):
    def test_no512_skips_avx512_run_and_report_column(self) -> None:
        seen_labels: list[str] = []

        def fake_run_cargo_bench(
            repo_root: Path,
            *,
            suite: str | None,
            label: str,
            features: str,
        ) -> dict[str, float]:
            self.assertIsNone(suite)
            self.assertTrue(features)
            seen_labels.append(label)
            return {"bench/example": float(len(seen_labels))}

        with TemporaryDirectory() as tmpdir:
            output_path = Path(tmpdir) / "simd_compare.html"
            with (
                patch("scripts.simd_compare.maybe_reexec_under_systemd_inhibit"),
                patch("scripts.simd_compare.write_cargo_config"),
                patch("scripts.simd_compare.remove_cargo_config"),
                patch(
                    "scripts.simd_compare.run_cargo_bench",
                    side_effect=fake_run_cargo_bench,
                ),
            ):
                result = simd_compare.main(
                    ["simd_compare.py", "--no512", "--output", str(output_path)]
                )

            report = output_path.read_text(encoding="utf-8")

        self.assertEqual(result, 0)
        self.assertEqual(
            seen_labels,
            [
                "znver3 scalar",
                "znver3 avx2",
                "znver4 scalar",
                "znver4 avx2",
            ],
        )
        self.assertNotIn("znver4 avx512", report)


if __name__ == "__main__":
    unittest.main()
