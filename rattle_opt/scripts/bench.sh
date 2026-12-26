#!/usr/bin/env bash
set -euo pipefail

# Portable pinned CPU-0 multi-arm benchmark + linked binary cost audit comparing
# unmodified upstream/main vs perf/estrin-polynomial-eval + Rattle FFI kernels.

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd "$SCRIPT_DIR/../.." && pwd)"
RATTLE_OPT="$REPO_ROOT/rattle_opt"
ROUNDS="${1:-25}"
SCRATCH_DIR="${STATRS_SCRATCH_DIR:-$HOME/scratch/statrs-bench-$$}"
UPSTREAM_REF="${STATRS_UPSTREAM_REF:-upstream/main}"
TOPIC_REF="${STATRS_TOPIC_REF:-perf/estrin-polynomial-eval}"

cleanup() {
    rm -rf "$SCRATCH_DIR"
}
trap cleanup EXIT

if [ ! -f "$RATTLE_OPT/build/libstatrs_rattle.so" ]; then
    echo "error: $RATTLE_OPT/build/libstatrs_rattle.so missing; build via check.sh first" >&2
    exit 1
fi

mkdir -p "$SCRATCH_DIR/upstream" "$SCRATCH_DIR/topic" "$SCRATCH_DIR/size_up/src" "$SCRATCH_DIR/size_top/src"

git -C "$REPO_ROOT" archive "$UPSTREAM_REF" | tar -x -C "$SCRATCH_DIR/upstream"
git -C "$REPO_ROOT" archive "$TOPIC_REF" | tar -x -C "$SCRATCH_DIR/topic"

build_harness() {
    local target_dir="$1"
    local out_dir="$2"
    mkdir -p "$out_dir/src"
    cp "$RATTLE_OPT/harness/src/main.rs" "$out_dir/src/main.rs"
    cat > "$out_dir/Cargo.toml" <<EOF
[package]
name = "statrs_bench_harness"
version = "0.1.0"
edition = "2024"

[dependencies]
statrs = { path = "$target_dir" }
EOF
    cat > "$out_dir/build.rs" <<EOF
fn main() {
    println!("cargo:rustc-link-search=native=$RATTLE_OPT/build");
    println!("cargo:rustc-link-lib=dylib=statrs_rattle");
    println!("cargo:rustc-link-arg=-Wl,-rpath,$RATTLE_OPT/build");
}
EOF
    cargo build --release --manifest-path "$out_dir/Cargo.toml" --quiet
}

build_size_probe() {
    local target_dir="$1"
    local out_dir="$2"
    cat > "$out_dir/Cargo.toml" <<EOF
[package]
name = "statrs_size_probe"
version = "0.1.0"
edition = "2024"

[dependencies]
statrs = { path = "$target_dir", default-features = false }
EOF
    cat > "$out_dir/src/main.rs" <<'EOF'
use statrs::function::{erf, evaluate};
use std::hint::black_box;

fn main() {
    let c: [f64; 8] = [0.1, 0.2, 0.3, 0.4, 0.5, 0.6, 0.7, 0.8];
    let x = black_box(0.42_f64);
    let y = evaluate::polynomial(x, black_box(&c)) + erf::erf(x) + erf::erf_inv(x);
    println!("{y}");
}
EOF
    cargo build --release --manifest-path "$out_dir/Cargo.toml" --quiet
}

echo "=== Host & toolchain ==="
uname -srvm
lscpu | grep -E "Model name:" | head -n 1 || true
rustc --version
cargo --version
echo "upstream_ref=$UPSTREAM_REF ($(git -C "$REPO_ROOT" rev-parse --short "$UPSTREAM_REF"))"
echo "topic_ref=$TOPIC_REF ($(git -C "$REPO_ROOT" rev-parse --short "$TOPIC_REF"))"

build_harness "$SCRATCH_DIR/upstream" "$SCRATCH_DIR/h_up"
build_harness "$SCRATCH_DIR/topic" "$SCRATCH_DIR/h_top"

echo "=== FFI Parity ==="
"$SCRATCH_DIR/h_up/target/release/statrs_bench_harness" parity-horner
"$SCRATCH_DIR/h_top/target/release/statrs_bench_harness" parity-estrin

echo "=== Accuracy & Compatibility vs Independent Reference ==="
"$SCRATCH_DIR/h_up/target/release/statrs_bench_harness" dump "$SCRATCH_DIR/oracle_up.csv"
"$SCRATCH_DIR/h_top/target/release/statrs_bench_harness" dump "$SCRATCH_DIR/oracle_top.csv"
sha256sum "$SCRATCH_DIR/oracle_up.csv" "$SCRATCH_DIR/oracle_top.csv"
python3 "$RATTLE_OPT/scripts/ref_accuracy.py" "$SCRATCH_DIR/oracle_up.csv" "$SCRATCH_DIR/oracle_top.csv"

echo "=== Pinned CPU-0 Multi-Arm Benchmark (default baseline x86-64, rounds=$ROUNDS) ==="
taskset -c 0 "$SCRATCH_DIR/h_up/target/release/statrs_bench_harness" bench upstream-shipped "$ROUNDS"
taskset -c 0 "$SCRATCH_DIR/h_top/target/release/statrs_bench_harness" bench native-backport "$ROUNDS"

echo "=== Linked Code Size & Undefined Helpers (no_std statrs minimal probe) ==="
build_size_probe "$SCRATCH_DIR/upstream" "$SCRATCH_DIR/size_up"
build_size_probe "$SCRATCH_DIR/topic" "$SCRATCH_DIR/size_top"
size "$SCRATCH_DIR/size_up/target/release/statrs_size_probe" "$SCRATCH_DIR/size_top/target/release/statrs_size_probe"
nm -u "$SCRATCH_DIR/size_up/target/release/statrs_size_probe" | sort > "$SCRATCH_DIR/nm_up.txt"
nm -u "$SCRATCH_DIR/size_top/target/release/statrs_size_probe" | sort > "$SCRATCH_DIR/nm_top.txt"
echo "nm -u diff (empty means zero new runtime helpers):"
diff -u "$SCRATCH_DIR/nm_up.txt" "$SCRATCH_DIR/nm_top.txt" || true
