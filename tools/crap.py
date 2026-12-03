#!/usr/bin/env python3
"""CRAP score gate (Change Risk Anti-Patterns).

    CRAP(f) = CC(f)^2 * (1 - coverage(f))^3 + CC(f)

CC is cyclomatic complexity (from lizard); coverage is the share of f's executable lines
that the tests ran (from LCOV files: cargo llvm-cov for Rust, Vitest for the button).
A function scoring above the threshold fails the build. 30 is the usual limit.

Usage: crap.py [--threshold N] [--top N] --lcov FILE [--lcov FILE...] SOURCE_DIR_OR_FILE...
"""
import argparse
import os
import sys

import lizard

EXTENSIONS = (".rs", ".js")


def parse_lcov(paths, root):
    """file (relative to root) -> {line: hits}"""
    hits = {}
    for path in paths:
        current = None
        with open(path, encoding="utf-8") as f:
            for raw in f:
                line = raw.strip()
                if line.startswith("SF:"):
                    sf = line[3:]
                    full = sf if os.path.isabs(sf) else os.path.join(root, sf)
                    current = hits.setdefault(os.path.relpath(full, root), {})
                elif line.startswith("DA:") and current is not None:
                    number, count = line[3:].split(",")[:2]
                    n = int(number)
                    current[n] = max(current.get(n, 0), int(count))
                elif line == "end_of_record":
                    current = None
    return hits


def source_files(targets):
    for target in targets:
        if os.path.isfile(target):
            yield target
            continue
        for dirpath, _, files in os.walk(target):
            for name in sorted(files):
                if name.endswith(EXTENSIONS):
                    yield os.path.join(dirpath, name)


def crap(ccn, coverage):
    return ccn * ccn * (1 - coverage) ** 3 + ccn


def functions(targets, coverage_by_file, root):
    for path in source_files(targets):
        rel = os.path.relpath(os.path.abspath(path), root)
        lines = coverage_by_file.get(rel, {})
        for fn in lizard.analyze_file(path).function_list:
            span = [hits for n, hits in lines.items() if fn.start_line <= n <= fn.end_line]
            cov = (sum(1 for h in span if h > 0) / len(span)) if span else 0.0
            yield {
                "file": rel,
                "name": fn.name,
                "line": fn.start_line,
                "ccn": fn.cyclomatic_complexity,
                "coverage": cov,
                "measured": bool(span),
                "crap": crap(fn.cyclomatic_complexity, cov),
            }


def main(argv):
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--threshold", type=float, default=30.0)
    parser.add_argument("--top", type=int, default=10)
    parser.add_argument("--root", default=os.getcwd())
    parser.add_argument("--lcov", action="append", required=True, help="LCOV coverage file")
    parser.add_argument("sources", nargs="+", help="source files or folders")
    args = parser.parse_args(argv)
    lcovs, targets = args.lcov, args.sources
    root = os.path.abspath(args.root)

    everything = sorted(functions(targets, parse_lcov(lcovs, root), root), key=lambda r: -r["crap"])
    # A function with no coverage lines at all wasn't compiled for this platform (e.g. the
    # Windows-only code on Linux). It is scored by the run on its own platform instead.
    results = [r for r in everything if r["measured"]]
    skipped = [r for r in everything if not r["measured"]]
    failing = [r for r in results if r["crap"] > args.threshold]

    print(f"CRAP report: {len(results)} functions, threshold {args.threshold:g}")
    print(f"{'CRAP':>7} {'CC':>3} {'cover':>6}  function")
    for r in results[: args.top]:
        print(f"{r['crap']:7.1f} {r['ccn']:3d} {r['coverage']:6.0%}  {r['file']}:{r['line']} {r['name']}")
    for r in skipped:
        print(f"   skip         {r['file']}:{r['line']} {r['name']} (not built on this platform)")
    worst = results[0]["crap"] if results else 0
    print(f"Worst: {worst:.1f}. Over threshold: {len(failing)}.")
    for r in failing:
        print(f"FAIL {r['file']}:{r['line']} {r['name']} CRAP {r['crap']:.1f} (CC {r['ccn']}, coverage {r['coverage']:.0%})")
    return 1 if failing else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
