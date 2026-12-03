#!/bin/sh
# Runs every quality gate locally, the same ones CI runs.
# Needs: cargo, cargo-llvm-cov, cargo-mutants, node/npm, python3 (tools/.venv with lizard).
set -eu
cd "$(dirname "$0")/.."
export PATH="$HOME/.cargo/bin:$PATH"
# Distro Rust (no rustup) needs the system LLVM tools for coverage.
[ -x /usr/bin/llvm-cov ] && export LLVM_COV=/usr/bin/llvm-cov LLVM_PROFDATA=/usr/bin/llvm-profdata
PY=python3
[ -x tools/.venv/bin/python ] && PY=tools/.venv/bin/python

mkdir -p reports

echo "== Rust: format, lint"
cargo fmt --check
cargo clippy --all-targets -- -D warnings
echo "== Rust: tests + coverage"
cargo llvm-cov --lcov --output-path reports/rust.lcov
echo "== Button: tests + coverage"
npm run --silent coverage
echo "== CRAP gate (threshold 30)"
"$PY" tools/crap.py --lcov reports/rust.lcov --lcov reports/js-coverage/lcov.info src button
echo "== Mutation: button (Stryker)"
npm run --silent mutation
echo "== Mutation: helper (cargo-mutants)"
cargo mutants -j 4 -o reports
echo "All checks passed."
