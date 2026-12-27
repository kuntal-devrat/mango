#!/usr/bin/env python3
"""Turn a wptrunner `--log-wptreport` JSON file into a readable DOM report.

Usage:
    tools/wpt/generate_dom_report.py [REPORT_JSON] [-o OUT.md] [--prefix /dom/]

REPORT_JSON defaults to `wpt_report_fresh.json` in the repository root (the
path `tools/wpt/run_wpt.sh` writes by default). Nothing here is hardcoded to a
particular checkout or machine: every total is recomputed from the report, so
the resulting percentages always describe the run that produced the file.

A file only counts as passing when the harness completed *and* every subtest
passed, which is the only reading of the Web Platform Tests results that maps
onto browser compatibility.
"""

from __future__ import annotations

import argparse
import collections
import json
import pathlib
import sys

ROOT = pathlib.Path(__file__).resolve().parents[2]
DEFAULT_REPORT = ROOT / "wpt_report_fresh.json"
DEFAULT_OUTPUT = ROOT / "wpt_dom_report.md"

HARNESS_PASSING = {"PASS", "OK"}


def category_of(test_path: str, prefix: str) -> str:
    """Return the second path segment, e.g. `/dom/nodes/x.html` -> `nodes`."""
    rest = test_path
    if rest.startswith(prefix):
        rest = rest[len(prefix) :]
    parts = [p for p in rest.strip("/").split("/") if p]
    if len(parts) > 1:
        return parts[0]
    return "root"


def pct(numerator: int, denominator: int) -> str:
    return f"{numerator / denominator * 100:.1f}%" if denominator else "n/a"


def main(argv: list[str]) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("report", nargs="?", default=str(DEFAULT_REPORT))
    parser.add_argument("-o", "--output", default=str(DEFAULT_OUTPUT))
    parser.add_argument("--prefix", default="/dom/")
    args = parser.parse_args(argv)

    report_path = pathlib.Path(args.report)
    try:
        data = json.loads(report_path.read_text(encoding="utf-8"))
    except FileNotFoundError:
        print(f"no such report: {report_path}", file=sys.stderr)
        return 1
    except json.JSONDecodeError as error:
        print(f"{report_path} is not valid JSON: {error}", file=sys.stderr)
        return 1

    results = data.get("results") or []
    if not results:
        print(f"{report_path} contains no results", file=sys.stderr)
        return 1

    run_info = data.get("run_info") or {}
    subtest_status = collections.Counter()
    file_status = collections.Counter()
    categories: dict[str, dict[str, int]] = {}
    categories.setdefault("root", collections.Counter())
    failed: dict[str, list[tuple[str, str, str, str]]] = collections.defaultdict(list)
    passed: dict[str, list[tuple[str, int]]] = collections.defaultdict(list)

    for result in results:
        test_path = result.get("test", "")
        category = category_of(test_path, args.prefix)
        bucket = categories.setdefault(category, collections.Counter())
        bucket["files"] += 1

        status = result.get("status", "ERROR")
        file_status[status] += 1
        subtests = result.get("subtests") or []
        passing = sum(1 for s in subtests if s.get("status") == "PASS")
        for subtest in subtests:
            subtest_status[subtest.get("status", "FAIL")] += 1
        bucket["subtests"] += len(subtests)
        bucket["subtests_pass"] += passing

        if status in HARNESS_PASSING and passing == len(subtests):
            passed[category].append((test_path, len(subtests)))
            bucket["files_pass"] += 1
            continue

        if status == "TIMEOUT":
            reason = "harness TIMEOUT"
        elif status == "ERROR":
            reason = (result.get("message") or "harness ERROR").split("\n")[0]
        elif not subtests:
            reason = f"no subtests reported ({status})"
        else:
            first = next((s for s in subtests if s.get("status") != "PASS"), None)
            detail = ((first or {}).get("message") or (first or {}).get("status") or "FAIL")
            reason = f"{(first or {}).get('name', '')}: {detail}".strip()
            reason = reason.replace("\n", " ")
        if len(reason) > 110:
            reason = reason[:107] + "..."
        failed[category].append((test_path, status, f"{passing}/{len(subtests)}", reason))

    total_subtests = sum(subtest_status.values())
    total_files = len(results)
    total_pass_files = file_status["PASS"] + file_status["OK"]
    fully_passing = sum(len(v) for v in passed.values())

    lines: list[str] = []
    write = lines.append
    write("# Web Platform Tests — DOM conformance report\n")
    write(f"\nSource report: `{report_path.name}`  ")
    write(f"\nUpstream WPT revision: `{run_info.get('revision', 'unknown')}`  ")
    write(f"\nProduct: `{run_info.get('product', 'unknown')}`  ")
    write(f"\nScope: `{args.prefix}`\n")

    write("\n## Summary\n")
    write("\n| Metric | Result |\n|---|---|")
    write(f"| Test files evaluated | {total_files} |")
    write(
        f"| Test files fully passing | {fully_passing} "
        f"({pct(fully_passing, total_files)}) |"
    )
    write(
        f"| Test files with failing subtests | {fully_passing_safe(file_status, fully_passing)} |"
    )
    write(f"| Test files timed out | {file_status['TIMEOUT']} |")
    write(f"| Test files with harness error | {file_status['ERROR']} |")
    write(f"| Subtests executed | {total_subtests:,} |")
    write(
        f"| Subtests passing | {subtest_status['PASS']:,} "
        f"({pct(subtest_status['PASS'], total_subtests)}) |"
    )
    write("\nA test file counts as passing only when the harness completes and every\n"
          "subtest passes.\n")

    write("\n## By category\n")
    write("\n| Category | Files passing | File pass rate | Subtests passing | Subtest pass rate |\n"
          "|---|---|---|---|---|")
    for name in sorted(categories):
        bucket = categories[name]
        if not bucket["files"]:
            continue
        write(
            f"| `{args.prefix.rstrip('/')}/{name}` "
            f"| {bucket['files_pass']}/{bucket['files']} "
            f"| {pct(bucket['files_pass'], bucket['files'])} "
            f"| {bucket['subtests_pass']:,}/{bucket['subtests']:,} "
            f"| {pct(bucket['subtests_pass'], bucket['subtests'])} |"
        )

    write("\n## Failing files\n")
    for name in sorted(failed):
        rows = failed[name]
        if not rows:
            continue
        write(f"\n### `{args.prefix.rstrip('/')}/{name}` ({len(rows)} files)\n")
        write("\n| Test | Status | Subtests | First failure |\n|---|---|---|---|")
        for test_path, status, ratio, reason in rows:
            safe = reason.replace("|", "\\|")
            write(f"| `{test_path}` | {status} | {ratio} | {safe} |")

    write("\n## Fully passing files\n")
    for name in sorted(passed):
        rows = passed[name]
        if not rows:
            continue
        write(f"\n### `{args.prefix.rstrip('/')}/{name}` ({len(rows)} files)\n")
        for test_path, count in rows:
            write(f"- `{test_path}` ({count} subtests)")

    output = pathlib.Path(args.output)
    output.write_text("\n".join(lines) + "\n", encoding="utf-8")
    print(
        f"{fully_passing}/{total_files} files fully passing "
        f"({pct(fully_passing, total_files)}); "
        f"{subtest_status['PASS']:,}/{total_subtests:,} subtests "
        f"({pct(subtest_status['PASS'], total_subtests)}) -> {output}"
    )
    return 0


def fully_passing_safe(file_status: collections.Counter, fully_passing: int) -> int:
    """Files that ran but had at least one failing subtest."""
    return max(0, file_status["OK"] + file_status["PASS"] - fully_passing)


if __name__ == "__main__":
    raise SystemExit(main(sys.argv[1:]))
