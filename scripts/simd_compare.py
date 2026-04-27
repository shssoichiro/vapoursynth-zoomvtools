#!/usr/bin/env python3
"""Compare Criterion microbench timings across znver3/znver4 SIMD variants."""

import argparse
from datetime import datetime
import html
import os
import re
import shutil
import subprocess
import sys
from collections.abc import Sequence
from pathlib import Path

CONFIG_TEXT_TEMPLATE = '[build]\nrustflags = ["-C", "target-cpu={cpu}"]'
DEFAULT_OUTPUT = Path("simd_compare.html")
INHIBIT_ENV = "SIMD_COMPARE_INHIBITED"
BASELINE_LABEL = "znver3 scalar"
RUNS: list[tuple[str, str, str]] = [
    ("znver3 scalar", "znver3", "bench,static_simd,experimental"),
    ("znver3 avx2", "znver3", "bench,static_simd,experimental,avx2"),
    ("znver4 scalar", "znver4", "bench,static_simd,experimental"),
    ("znver4 avx2", "znver4", "bench,static_simd,experimental,avx2"),
    ("znver4 avx512", "znver4", "bench,static_simd,experimental,avx512"),
]
AVX512_LABEL = "znver4 avx512"
UNIT_TO_NS = {
    "ns": 1.0,
    "us": 1_000.0,
    "µs": 1_000.0,
    "μs": 1_000.0,
    "ms": 1_000_000.0,
    "s": 1_000_000_000.0,
}
TIME_RE = re.compile(
    r"time:\s*\[([\d.]+)\s*(ns|us|µs|μs|ms|s)\s+([\d.]+)\s*(ns|us|µs|μs|ms|s)\s+([\d.]+)\s*(ns|us|µs|μs|ms|s)\]"
)
NOISE_PREFIXES = (
    "Found ",
    "change:",
    "thrpt:",
    "slope",
    "mean",
    "std.",
    "median",
    "MAD",
    "Performance ",
    "Compiling ",
    "Finished ",
    "Running ",
    "Benchmarking ",
    "Warning:",
    "warning:",
    "error:",
)


def parse_criterion_output(text: str) -> dict[str, float]:
    """Extract benchmark names and Criterion mean times in nanoseconds."""
    results: dict[str, float] = {}
    pending_name: str | None = None

    for raw_line in text.splitlines():
        line = raw_line.rstrip()
        stripped = line.strip()
        if not stripped:
            continue

        time_match = TIME_RE.search(line)
        if time_match is not None:
            inline_name = line[: time_match.start()].strip()
            name = inline_name if _is_name_candidate(inline_name) else pending_name
            if name is None:
                continue

            results[name] = _parse_time_match(time_match)
            pending_name = None
            continue

        if _is_name_candidate(stripped):
            pending_name = stripped
            continue

        pending_name = None

    return results


def _is_name_candidate(line: str) -> bool:
    if not line or line.startswith(":") or line[0].isdigit():
        return False

    for prefix in NOISE_PREFIXES:
        if line.startswith(prefix):
            return False

    return True


def _parse_time_match(match: re.Match[str]) -> float:
    return float(match.group(3)) * UNIT_TO_NS[match.group(4)]


def format_ns(value_ns: float) -> str:
    """Format nanoseconds with Criterion-like human-readable units."""
    if value_ns < 1_000.0:
        scaled = value_ns
        unit = "ns"
    elif value_ns < 1_000_000.0:
        scaled = value_ns / 1_000.0
        unit = "µs"
    elif value_ns < 1_000_000_000.0:
        scaled = value_ns / 1_000_000.0
        unit = "ms"
    else:
        scaled = value_ns / 1_000_000_000.0
        unit = "s"

    return f"{scaled:.4g} {unit}"


def format_delta(baseline_ns: float, value_ns: float) -> str | None:
    """Format percent delta relative to baseline, hiding zero deltas."""
    delta = ((value_ns - baseline_ns) / baseline_ns) * 100.0
    if abs(delta) < 0.005:
        return None

    return f"{delta:+.2f}%"


def run_cargo_bench(
    repo_root: Path,
    *,
    suite: str | None,
    label: str,
    features: str,
) -> dict[str, float]:
    """Run cargo bench, stream output, and parse Criterion means."""
    command = ["cargo", "bench"]
    if suite is not None:
        command.extend(["--bench", suite])
    command.extend(["--no-default-features", "--features", features])

    process = subprocess.Popen(
        command,
        cwd=repo_root,
        stdout=subprocess.PIPE,
        stderr=subprocess.STDOUT,
        text=True,
        bufsize=1,
    )

    captured_lines: list[str] = []
    assert process.stdout is not None
    try:
        for line in process.stdout:
            captured_lines.append(line)
            sys.stdout.write(f"[{label}] {line}")
    finally:
        process.stdout.close()

    return_code = process.wait()
    captured_output = "".join(captured_lines)
    if return_code != 0:
        raise subprocess.CalledProcessError(
            return_code,
            command,
            output=captured_output,
        )

    return parse_criterion_output(captured_output)


def write_cargo_config(repo_root: Path, cpu: str) -> None:
    """Write target-cpu override used for each benchmark group."""
    cargo_dir = repo_root / ".cargo"
    cargo_dir.mkdir(parents=True, exist_ok=True)
    (cargo_dir / "config.toml").write_text(
        CONFIG_TEXT_TEMPLATE.format(cpu=cpu),
        encoding="utf-8",
    )


def remove_cargo_config(repo_root: Path) -> None:
    """Remove the temporary cargo config if present."""
    (repo_root / ".cargo" / "config.toml").unlink(missing_ok=True)


def maybe_reexec_under_systemd_inhibit(argv: Sequence[str]) -> None:
    """Re-exec under systemd-inhibit on Linux unless explicitly skipped."""
    if sys.platform != "linux":
        return
    if "--skip-inhibit" in argv:
        return
    if os.environ.get(INHIBIT_ENV) == "1":
        return

    systemd_inhibit = shutil.which("systemd-inhibit")
    if systemd_inhibit is None:
        print(
            "Warning: systemd-inhibit not found; continuing without sleep inhibition.",
            file=sys.stderr,
        )
        return

    env = os.environ.copy()
    env[INHIBIT_ENV] = "1"
    command = [
        systemd_inhibit,
        "--what=sleep:idle",
        "--why=vapoursynth-zoomvtools simd_compare benchmark",
        "--mode=block",
        "python3",
        str(Path(__file__).resolve()),
        *argv[1:],
    ]
    os.execvpe(systemd_inhibit, command, env)


def select_runs(*, include_avx512: bool) -> list[tuple[str, str, str]]:
    """Return benchmark matrix, optionally excluding AVX-512 runs."""
    if include_avx512:
        return RUNS

    return [run for run in RUNS if run[0] != AVX512_LABEL]


def render_html(
    rows: list[str],
    results: dict[str, dict[str, float]],
    *,
    runs: Sequence[tuple[str, str, str]],
    suite: str | None,
) -> str:
    """Render a self-contained dark-theme HTML report."""
    metadata = [datetime.now().astimezone().isoformat(timespec="seconds")]
    if suite is not None:
        metadata.append(f"suite={suite}")

    body_rows: list[str] = []
    for benchmark in rows:
        cells = [f'<th scope="row">{html.escape(benchmark)}</th>']
        benchmark_results = results.get(benchmark, {})
        baseline = benchmark_results.get(BASELINE_LABEL)

        for column, _, _ in runs:
            value = benchmark_results.get(column)
            if value is None:
                cells.append('<td><span class="missing">&mdash;</span></td>')
                continue

            formatted_value = html.escape(format_ns(value))
            if column == BASELINE_LABEL or baseline is None:
                cells.append(f'<td><span class="time">{formatted_value}</span></td>')
                continue

            delta = format_delta(baseline, value)
            if delta is None:
                cells.append(f'<td><span class="time">{formatted_value}</span></td>')
                continue

            delta_class = "delta-neg" if value < baseline else "delta-pos"
            cells.append(
                "<td>"
                f'<span class="time">{formatted_value}</span>'
                f'<span class="delta {delta_class}">{html.escape(delta)}</span>'
                "</td>"
            )

        body_rows.append(f"<tr>{''.join(cells)}</tr>")

    header_cells = "\n".join(
        f"          <th>{html.escape(label)}</th>" for label, _, _ in runs
    )

    return f"""<!DOCTYPE html>
<html lang="en">
<head>
  <meta charset="utf-8">
  <meta name="viewport" content="width=device-width, initial-scale=1">
  <title>SIMD Comparison</title>
  <style>
    body {{
      margin: 0;
      background: #1e1e1e;
      color: #e6e6e6;
      font-family: ui-monospace, SFMono-Regular, Menlo, Consolas, monospace;
    }}
    main {{
      padding: 24px;
    }}
    h1 {{
      margin: 0 0 8px;
    }}
    p {{
      margin: 0 0 24px;
      color: #b8b8b8;
    }}
    table {{
      width: 100%;
      border-collapse: collapse;
    }}
    thead th {{
      background: #2a2a2a;
    }}
    tbody tr:nth-child(odd) {{
      background: #242424;
    }}
    tbody tr:nth-child(even) {{
      background: #1e1e1e;
    }}
    th,
    td {{
      padding: 6px 10px;
      border-bottom: 1px solid #333;
      text-align: right;
      vertical-align: top;
    }}
    th:first-child,
    td:first-child {{
      text-align: left;
    }}
    .time {{
      font-variant-numeric: tabular-nums;
    }}
    .delta {{
      margin-left: 6px;
      font-size: 0.85em;
      opacity: 0.9;
    }}
    .delta-neg {{
      color: #5fd17a;
    }}
    .delta-pos {{
      color: #ff7b72;
    }}
    .missing {{
      color: #b8b8b8;
    }}
  </style>
</head>
<body>
  <main>
    <h1>SIMD Comparison</h1>
    <p>{html.escape(" | ".join(metadata))}</p>
    <table>
      <thead>
        <tr>
          <th>Benchmark</th>
{header_cells}
        </tr>
      </thead>
      <tbody>
        {"".join(body_rows)}
      </tbody>
    </table>
  </main>
</body>
</html>
"""


def build_argument_parser() -> argparse.ArgumentParser:
    """Build the command-line interface."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "--suite",
        help="Criterion bench suite name to pass to cargo bench",
    )
    parser.add_argument(
        "--output",
        type=Path,
        default=DEFAULT_OUTPUT,
        help="HTML report path (default: ./simd_compare.html)",
    )
    parser.add_argument(
        "--skip-inhibit",
        action="store_true",
        help="Skip Linux systemd-inhibit re-exec wrapper",
    )
    parser.add_argument(
        "--no512",
        action="store_true",
        help="Skip znver4 AVX-512 benchmark run and report column",
    )
    return parser


def main(argv: Sequence[str] | None = None) -> int:
    """Run benchmark matrix and write HTML comparison report."""
    args_list = list(sys.argv if argv is None else argv)
    maybe_reexec_under_systemd_inhibit(args_list)

    parser = build_argument_parser()
    args = parser.parse_args(args_list[1:])
    runs = select_runs(include_avx512=not args.no512)

    repo_root = Path(__file__).resolve().parent.parent
    rows: list[str] = []
    results: dict[str, dict[str, float]] = {}
    current_cpu: str | None = None
    current_label = ""

    try:
        (repo_root / ".cargo").mkdir(parents=True, exist_ok=True)
        for current_label, cpu, features in runs:
            if cpu != current_cpu:
                write_cargo_config(repo_root, cpu)
                current_cpu = cpu

            parsed = run_cargo_bench(
                repo_root,
                suite=args.suite,
                label=current_label,
                features=features,
            )
            if not parsed:
                print(
                    f"Warning: no benchmarks parsed for {current_label}",
                    file=sys.stderr,
                )

            for benchmark, value in parsed.items():
                if benchmark not in results:
                    results[benchmark] = {}
                    rows.append(benchmark)
                results[benchmark][current_label] = value
    except subprocess.CalledProcessError:
        print(f"Error: benchmark run failed for {current_label}", file=sys.stderr)
        return 1
    except KeyboardInterrupt:
        print("Interrupted.", file=sys.stderr)
        return 130
    finally:
        remove_cargo_config(repo_root)

    output_path = args.output if args.output.is_absolute() else repo_root / args.output
    output_path.parent.mkdir(parents=True, exist_ok=True)
    output_path.write_text(
        render_html(rows, results, runs=runs, suite=args.suite),
        encoding="utf-8",
    )
    print(f"Wrote report to {output_path} ({len(rows)} benchmarks).")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
