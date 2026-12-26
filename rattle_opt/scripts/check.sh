#!/usr/bin/env bash
set -euo pipefail

# Portable end-to-end verification gate for statrs rattle_opt proofs, FFI parity,
# accuracy, native tests, format/lint/no_std/cross-target checks, and benchmark.

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd "$SCRIPT_DIR/../.." && pwd)"
RATTLE_OPT="$REPO_ROOT/rattle_opt"
RATTLE_DSP="${RATTLE_DSP:-$HOME/rattle}"
DISK_CACHE="${RATTLE_BAZEL_DISK_CACHE:-$HOME/.cache/rattle-bazel-disk-cache}"
TOPIC_REF="${STATRS_TOPIC_REF:-perf/estrin-polynomial-eval}"
SCRATCH_DIR="${STATRS_CHECK_SCRATCH:-$HOME/scratch/statrs-check-$$}"

cleanup() {
    rm -rf "$SCRATCH_DIR"
}
trap cleanup EXIT

BAZEL_OVERRIDES=()
if [ -d "$RATTLE_DSP/rattle" ] && [ -d "$RATTLE_DSP/proofs" ]; then
    BAZEL_OVERRIDES=(
        "--override_module=rattle=$RATTLE_DSP/rattle"
        "--override_module=rattle_dsp_proofs=$RATTLE_DSP/proofs"
    )
fi

echo "=== 1. Rattle proofs & libstatrs_rattle.so ==="
(
    cd "$RATTLE_OPT"
    bazel test \
        --disk_cache="$DISK_CACHE" \
        --nocache_test_results \
        "${BAZEL_OVERRIDES[@]}" \
        @rattle_dsp_proofs//dsp_core:dsp_core_test //base/... //opt/...
    bazel build \
        --disk_cache="$DISK_CACHE" \
        "${BAZEL_OVERRIDES[@]}" \
        //:statrs_bridge //:libstatrs_rattle.so
    mkdir -p build
    cp -f bazel-bin/libstatrs_rattle.so build/libstatrs_rattle.so
    bazel shutdown
)

echo "=== 2. Zero-axiom, zero-duplicate, zero-ud2 audit ==="
if grep -rnE '\b(axiom|admit|sorry)\b|proved\s*=\s*False' \
    "$RATTLE_OPT/base" "$RATTLE_OPT/opt" "$RATTLE_OPT/src" "$RATTLE_OPT/proofs" "$RATTLE_OPT/BUILD.bazel"; then
    echo "FAIL: found axiom/admit/sorry/proved=False" >&2
    exit 1
fi
echo "0 axioms / 0 proved=False"

if [ -f "$RATTLE_DSP/docs/dsp/tools/dup_scan.py" ]; then
    DUP_OUT="$(python3 "$RATTLE_DSP/docs/dsp/tools/dup_scan.py" --min 2 --extra "$RATTLE_OPT")"
    echo "$DUP_OUT"
    if echo "$DUP_OUT" | grep -q "DUPLICATE OF dsp_core"; then
        echo "FAIL: duplicate of dsp_core detected" >&2
        exit 1
    fi
fi

UD2_COUNT="$(objdump -d -j .text "$RATTLE_OPT/build/libstatrs_rattle.so" | grep -c ud2 || true)"
echo "libstatrs_rattle.so .text ud2 count: $UD2_COUNT"
if [ "$UD2_COUNT" -ne 0 ]; then
    echo "FAIL: unexpected ud2 in libstatrs_rattle.so" >&2
    exit 1
fi

echo "=== 3. Verify clean topic branch ($TOPIC_REF) has zero rattle leakage ==="
if git -C "$REPO_ROOT" ls-tree -r --name-only "$TOPIC_REF" | grep -qE '^rattle_opt/|\.rt$|\.antt$|BUILD\.bazel|MODULE\.bazel'; then
    echo "FAIL: rattle files leaked onto $TOPIC_REF" >&2
    exit 1
fi
echo "Zero rattle leakage on $TOPIC_REF"

echo "=== 4. Native tests, fmt, clippy, no_std, wasm32, Cortex-M on $TOPIC_REF ==="
mkdir -p "$SCRATCH_DIR/topic"
git -C "$REPO_ROOT" archive "$TOPIC_REF" | tar -x -C "$SCRATCH_DIR/topic"
(
    cd "$SCRATCH_DIR/topic"
    cargo fmt -- --check
    RUSTFLAGS="-Dwarnings" cargo clippy --all-targets
    RUSTFLAGS="-Dwarnings" cargo test --release
    cargo check --no-default-features --lib
    if rustup target list --installed | grep -qx wasm32-unknown-unknown; then
        cargo check --target wasm32-unknown-unknown --no-default-features --lib
    fi
    if rustup target list --installed | grep -qx thumbv7em-none-eabi; then
        cargo check --target thumbv7em-none-eabi --no-default-features --lib
    fi
)

echo "=== 5. FFI parity, independent reference accuracy, pinned CPU-0 benchmark, and size audit ==="
bash "$SCRIPT_DIR/bench.sh" 25

echo "=== ALL CHECKS PASSED ==="
