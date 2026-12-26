# Flow Ledger: `statrs-dev/statrs`

## 1. Session & Policy Audit

- **Repository:** `statrs-dev/statrs` (fork: `offlineartisan/statrs`)
- **Base branch & commit:** `upstream/main` @ `55dfea2` (`[autofix.ci] apply automated fixes`)
- **Effective license:** `MIT` (repo root `LICENSE.md` and `Cargo.toml`; `src/function/evaluate.rs` and `src/function/erf.rs` have no separate headers and inherit `MIT`). Permissive license; no copyleft restriction. `rattle-opt` stays local unless user approves publishing.
- **AI policy:** None (no `AI_POLICY.md` or `CONTRIBUTING.md`; `README.md` Contributing section focuses on precision checks via `prec`/`approx`, `cargo fmt`, and tests).
- **Issue-first rule:** None.
- **PR template / rules:** No `.github/PULL_REQUEST_TEMPLATE.md`; `README.md` encourages Conventional Commits, `cargo fmt -- --check`, `RUSTFLAGS="-Dwarnings" cargo clippy --all-targets`, `cargo test`, and `no_std` / `wasm32` checks (per `.github/workflows/test.yml`).
- **Work in flight:** Queried `gh pr list --repo statrs-dev/statrs --state all --limit 25`. Open PRs `#483`–`#504` touch `src/distribution/*`, `src/statistics/*`, `src/stats_tests/*`, and `src/function/gamma.rs` (`#493`). Zero open or recent PRs touch `src/function/evaluate.rs` or `src/function/erf.rs`.
- **Crate invariants (`src/lib.rs`, `Cargo.toml`, `src/function/erf.rs`):**
  - `#![forbid(unsafe_code)]`, `#![cfg_attr(not(feature = "std"), no_std)]`, edition `2024`, MSRV `1.89.0`.
  - `src/function/erf.rs:675-677` explicitly avoids `f64::mul_add` because baseline x86-64 falls back to software FMA.
- **Target symbol:** `statrs::function::evaluate::polynomial` (`src/function/evaluate.rs`), called 42 times in `src/function/erf.rs` (28 in `erf_impl` with lengths `4..=8`, 14 in `erf_inv_impl` with lengths `7..=11`) and transitively by `erf`, `erfc`, `erf_inv`, `erfc_inv`, `Normal::{cdf, sf, inverse_cdf}`, `LogNormal::{cdf, sf, inverse_cdf}`, `Levy`, and `beta::temme`.

## 2. Step 1 — Oracle & Precision Contract

- **Precision regime:** **Regime C** (algebraic equivalence over `ℚ` + `IsFinite` + explicit IEEE-754 binary64 forward rounding error bound via `Near`/`Estimate`, staying within `statrs`'s `prec` tolerances and passing all unmodified `assert_eq!` tests).
- **Frozen upstream oracle (`55dfea2`):**
  - `oracle_up.csv` (3,624 outputs across `poly5..10`, `erf`, `erfc`, `erf_inv`, `erfc_inv`, `Normal::cdf`, `Normal::inverse_cdf`, `LogNormal::cdf`, `gamma`):
    `sha256 = ddccf27280b634ff2a1b9faa9702e577bb7eacbf644467e6769958b85897967d`
- **Candidate Estrin oracle (`1ca5e7b`):**
  - `oracle_top.csv`:
    `sha256 = 57c57b5beca07786121372e8be7e9d25129fa5a54336b9f90a4934d8889d744a`
- **Independent accuracy reference:** Python stdlib `fractions.Fraction` (exact rational arithmetic rounded once to `f64`) for `evaluate::polynomial`, and `math.erf` / `math.erfc` for `erf`/`erfc` (`rattle_opt/scripts/ref_accuracy.py`).
- **Baseline upstream test suite (`55dfea2`):** `cargo test --release` — 836 unit tests passed (2 ignored), 0 integration tests run (4 ignored NIST), 195 doctests passed.

## 3. Step 2 & 3 — Portable Rattle Proofs & Direct Rust FFI

- **Jev proof match:** Ran `jev_proof_match.py match src/function/evaluate.rs` (returned local parser error on `dsp_core`'s `load_f64x4`); inspected `$RATTLE_DSP/proofs/dsp_core/` directly per `SKILL.md` §2.2.
- **Reused `@rattle_dsp_proofs//dsp_core` components (0 duplicates):**
  - Kernels: `add64`, `mul64`
  - Specs: `Lanes::{clane_f64, lane_f64}`, `Exp::{poly5_horner_q, poly5_estrin_q}`
  - Lemmas: `ExpAlgebra::estrin5_eq_horner5_q`, `Canon::canon`, `Near::{Near, Near-of-canon, Near-self, ulp}`, `Estimate::{add, check, given, mul}`, `ErrorFloats::{IsFinite, huge, rat_inward, real, tiny}`, `ErrorLinear::{atom, follows, linear}`
- **Proved crates (`#![total]`, `proved = True`, 0 axioms, 0 `dsp_core` duplicates):**
  - `//base:statrs_base` (`rattle_opt/base/`): scalar & batch binary64 Horner (`poly5..8_horner_scalar`, `poly5..8_horner_batch`) with exact IEEE-754 unfused `*`/`+` contracts.
  - `//opt:statrs_opt` (`rattle_opt/opt/`): scalar & batch binary64 Estrin (`poly5..8_estrin_scalar`, `poly5..8_estrin_batch`), plus:
    - Exact algebraic equivalence over `ℚ`: `estrin5_eq_horner5_q` (reused from `dsp_core`), `estrin6_eq_horner6_q`, `estrin7_eq_horner7_q`, `estrin8_eq_horner8_q` (proved via `ring`).
    - Regime C binary64 forward error bounds over `ℝ` (`|z| ≤ 1`, `|c_i| ≤ sc`) bridging directly to exact Horner over `ℝ`:
      - `poly5_estrin64_near` / `poly5_estrin64_canon_near`: `error ≤ 32 * ulp(binary64) * sc`
      - `poly6_estrin64_near` / `poly6_estrin64_canon_near`: `error ≤ 42 * ulp(binary64) * sc`
      - `poly7_estrin64_near` / `poly7_estrin64_canon_near`: `error ≤ 53 * ulp(binary64) * sc`
      - `poly8_estrin64_near` / `poly8_estrin64_canon_near`: `error ≤ 68 * ulp(binary64) * sc`
  - `//:statrs_bridge` + `//:libstatrs_rattle.so` (`rattle_opt/src/lib.rt`, `rattle_opt/include/statrs_rattle.h`): exports paired `statrs_rattle_poly{5..8}_{base,opt}`.
- **Bazel verification (`--nocache_test_results`):**
  - `@rattle_dsp_proofs//dsp_core:dsp_core_test`: PASSED
  - `//base:statrs_base_test`: PASSED
  - `//opt:statrs_opt_test`: PASSED
  - `dup_scan.py --min 2 --extra rattle_opt`: 0 duplicates of `dsp_core`.
  - Axiom scan: 0 axioms, 0 `admit`/`sorry`, 0 `proved = False`.
  - Disassembly audit (`objdump -d -j .text rattle_opt/build/libstatrs_rattle.so`): `0` `ud2` instructions.
- **Rattle planted-bug check:**
  - Mutated `poly7_estrin_scalar` in `rattle_opt/opt/src/lib.rt` (`add64(q0, mul64(z4, q1))` -> `add64(q0, mul64(z2, q1))`).
  - `bazel test //opt:statrs_opt_test` FAILED TO BUILD (proof checker rejected `goal returns, line 78`). Restored and re-verified green with `--nocache_test_results`.
- **Direct Rust FFI parity (`rattle_opt/harness/`, 4,096 inputs in `[-0.95, 0.95]` per degree):**
  - Unmodified upstream (`55dfea2`) vs `statrs_rattle_poly{5..8}_base`: **0 ULP** across all 4 degrees.
  - Native Estrin backport (`1ca5e7b`) vs `statrs_rattle_poly{5..8}_opt`: **0 ULP** across all 4 degrees.
  - `rattle_base` vs `rattle_opt` max abs diff: `deg5 = 2.082e-17` (bound `4.807e-16`), `deg6 = 2.776e-17` (bound `3.765e-16`), `deg7 = 4.163e-17` (bound `4.187e-16`), `deg8 = 3.331e-16` (bound `2.543e-15`).
- **Reusable proof candidate for `dsp_core` (not auto-pushed):**
  - `estrin6..8_eq_horner6..8_q` and `poly5..8_estrin64_near` generalize `dsp_core::ExpAlgebra::estrin5_eq_horner5_q` to degrees 6–8 with `Near`/`Estimate` forward bounds.

## 4. Step 4 — Native Backport, Triage, Planted-Bug Checks & Multi-Target Verification

### Optimization Triage
- **Bucket A (backported to `perf/estrin-polynomial-eval` @ `1ca5e7b`):**
  - Branchless Estrin slice-pattern specialization for `len == 0..=11` (degrees `0..=10`, covering 100% of the 42 `evaluate::polynomial` calls in `src/function/erf.rs`) using `z2 = z * z` and `z4 = z2 * z2` with unfused binary64 `*`/`+` (no software `mul_add`, `no_std`, `#![forbid(unsafe_code)]`).
  - Outlined `#[inline(never)] fn polynomial_long` using `as_chunks::<4>()` 4-way Estrin blocks for `len > 11`, keeping `#[inline(always)] pub fn polynomial` loop-free so LLVM constant-folds the `match` at fixed-length call sites (`erf_impl`, `erf_inv_impl`, and external fixed-slice callers) and hoists dispatch out of dynamic-slice loops.
- **Bucket B (Rattle-only, not backported):**
  - Machine-checked `#![total]` / `Near` formal refinement verdicts and `rattle_join` whole-program batch `.so` kernels.

### Inline Strategy A/B Finding
- With plain `#[inline]` (even with `polynomial_long` outlined), LLVM refused to inline `polynomial` into `erf_impl` (leaving 11 out-of-line calls and indirect jump-table dispatch in caller loops, regressing dynamic `poly5..10` to `4.6–6.3 ns`).
- Switching `polynomial` to `#[inline(always)]` with `#[inline(never)] polynomial_long` eliminated all 28 calls inside `erf_impl` and all 14 calls inside `erf_inv_impl`, dropping dynamic `poly5..10` to `3.1–3.9 ns` and const-len `poly5..10` to `0.87–3.38 ns`.

### Native Planted-Bug Checks (`src/function/evaluate.rs`)
Every mutation was injected into `src/function/evaluate.rs`, confirmed RED via `cargo test --release --lib function::evaluate`, and restored:
1. `deg6 (len=7)`: `p2 + z2 * c6` -> `p2 + z * c6` — CAUGHT by `test_polynomial_degrees_match_horner`.
2. `deg7 (len=8)`: `q0 + z4 * q1` -> `q0 + z2 * q1` — CAUGHT by `test_polynomial_degrees_match_horner`.
3. `deg8 (len=9)`: `q1 + z4 * c8` -> `q1 + z2 * c8` — CAUGHT by `test_polynomial_degrees_match_horner`.
4. `deg10 (len=11)`: `(c8 + z * c9) + z2 * c10` -> `(c8 + z * c9) + z * c10` — CAUGHT by `test_polynomial_degrees_match_horner`.
5. `fallback (len>=12)`: `acc * z4 + block` -> `acc * z2 + block` — CAUGHT by `test_polynomial_degrees_match_horner`.

### Accuracy vs Independent Reference & Compatibility vs Oracle
(`rattle_opt/scripts/ref_accuracy.py`, comparing `upstream/main` @ `55dfea2` vs `perf/estrin-polynomial-eval` @ `1ca5e7b`; polynomial reference = Python exact `fractions.Fraction`, `erf`/`erfc` reference = `math.erf`/`math.erfc`):

| Group | Samples | Differing | Max Base vs Cand ULP | Max Base vs Ref ULP | Max Cand vs Ref ULP | Closer to Ref | Farther from Ref |
|---|---:|---:|---:|---:|---:|---:|---:|
| `poly5` | 256 | 145 | 14 | 15 | 14 | 62 | 83 |
| `poly6` | 256 | 136 | 26 | 37 | 52 | 63 | 73 |
| `poly7` | 256 | 178 | 35 | 15 | 31 | 72 | 106 |
| `poly8` | 256 | 172 | 256 | 443 | 699 | 61 | 111 |
| `poly9` | 256 | 145 | 76 | 26 | 60 | 48 | 97 |
| `poly10` | 256 | 174 | 51 | 51 | 29 | 76 | 98 |
| `erf` | 535 | 2 | 1 | 1 | 1 | 2 | 0 |
| `erfc` | 535 | 2 | 1 | 2 | 2 | 1 | 1 |
| `erf_inv` | 255 | 13 | 1 | — | — | — | — |
| `erfc_inv` | 255 | 10 | 1 | — | — | — | — |
| `normal_cdf` | 256 | 2 | 1 | — | — | — | — |
| `normal_icdf` | 256 | 11 | 2 | — | — | — | — |
| `lognormal_cdf` | 256 | 2 | 1 | — | — | — | — |
| `gamma` | 256 | 0 | 0 | — | — | — | — |

Worst individual diffs:
- `erf`: `x = -5.10763209393346074e-01`, base = `-5.29907316535766948e-01`, cand = `-5.29907316535767059e-01` (1 ULP, closer to `math.erf`)
- `erfc`: `x = 8.45401174168297409e-01`, base = `2.31861356605100100e-01`, cand = `2.31861356605100127e-01` (1 ULP)
- `normal_icdf`: `x = 5.80392156701960760e-01`, base = `2.02896811383137782e-01`, cand = `2.02896811383137726e-01` (2 ULP)
- `poly8` (near zero crossing `P(x) ≈ 6.7e-5`): `x = -6.81764705882352939e-01`, base = `6.71800809880808425e-05`, cand = `6.71800809880773730e-05` (256 ULP relative to `6.7e-5`, abs diff `3.47e-18`)

### Multi-Target Verification Matrix

| Target / Gate | Command | Status | Label |
|---|---|---|---|
| x86-64 Linux default release tests | `RUSTFLAGS="-Dwarnings" cargo test --release` | 837 lib + 195 doc passed, 0 failed | **run** |
| Formatter | `cargo fmt -- --check` | Passed | **run** |
| Clippy (`-Dwarnings`) | `RUSTFLAGS="-Dwarnings" cargo clippy --all-targets` | Passed | **run** |
| `no_std` x86-64 | `cargo check --no-default-features --lib` | Passed | **compiled only** |
| WebAssembly `wasm32-unknown-unknown` `no_std` | `cargo check --target wasm32-unknown-unknown --no-default-features --lib` | Passed | **compiled only** |
| ARM Cortex-M `thumbv7em-none-eabi` `no_std` | `cargo check --target thumbv7em-none-eabi --no-default-features --lib` | Passed | **compiled only** |
| ARM64 Linux (`aarch64-unknown-linux-musl` + `qemu-aarch64-static`) | `cargo test --release --target aarch64-unknown-linux-musl --lib -- function::evaluate function::erf distribution::normal` | 22/22 passed (no ARM speed claims) | **run** |
| macOS / Windows real hardware | Upstream CI | Not run locally | **not tested** |

### Pinned CPU-0 Multi-Arm Benchmark
- **Host:** Linux `7.3.6-11-omarchy` x86_64, **AMD Ryzen 9 7900X3D 12-Core Processor**, pinned CPU-0 (`taskset -c 0`)
- **Compiler & flags:** `rustc 1.100.1` (`20ddd0171`), `cargo build --release` (default baseline `x86_64-unknown-linux-gnu`, SSE2, no `-C target-cpu=native`, default features `std,nalgebra,rand`)
- **Protocol:** 5 warm-up rounds + **25 measured rounds** (median ns/elem reported), `n = 4096`, `iters = 256` (throughput), `lat_n = 262,144` (latency), `iters = 64` (end-to-end functions).

#### `evaluate::polynomial` microbenchmarks (ns/elem, authoritative `check.sh` pinned CPU-0 run)

| Degree (len) | Upstream Dyn | Backport Dyn | Speedup (Dyn) | Upstream Const-Len | Backport Const-Len | Speedup (Const-Len) | Upstream Latency | Backport Latency | Speedup (Latency) | Rattle Base FFI (batch) | Rattle Opt FFI (batch) |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| deg 5 (6) | 4.480 | 1.951 | **2.30x** | 4.450 | 1.208 | **3.68x** | 8.801 | 4.392 | **2.00x** | 0.364 | 0.420 |
| deg 6 (7) | 4.526 | 1.787 | **2.53x** | 4.492 | 0.963 | **4.66x** | 10.040 | 4.801 | **2.09x** | 0.477 | 0.504 |
| deg 7 (8) | 4.406 | 1.963 | **2.24x** | 4.422 | 1.549 | **2.85x** | 11.235 | 5.205 | **2.16x** | 0.615 | 0.613 |
| deg 8 (9) | 4.533 | 2.315 | **1.96x** | 4.558 | 1.833 | **2.49x** | 12.502 | 6.019 | **2.08x** | 0.764 | 0.730 |
| deg 9 (10) | 4.663 | 2.359 | **1.98x** | 4.725 | 1.862 | **2.54x** | 13.714 | 6.190 | **2.22x** | — | — |
| deg 10 (11) | 5.209 | 3.364 | **1.55x** | 5.216 | 2.734 | **1.91x** | 15.090 | 6.353 | **2.38x** | — | — |
| deg 15 (16, fallback) | 7.246 | 5.165 | **1.40x** | 7.246 | 5.409 | **1.34x** | 21.237 | 8.458 | **2.51x** | — | — |

*Note on Rattle FFI batch vs scalar native:* `libstatrs_rattle.so` takes a contiguous `&[f64]` slice of 4,096 inputs and LLVM auto-vectorizes across lanes (`0.36–0.76 ns/elem`), hiding intra-lane Horner latency across independent lanes. Native `statrs::function::evaluate::polynomial` is a scalar `(f64, &[f64]) -> f64` API called inside branchy rational intervals (`erf_impl`, `erf_inv_impl`).

#### End-to-end `statrs` special functions & distributions (ns/elem)

| Workload | Upstream (`55dfea2`) | Backport (`1ca5e7b`) | Speedup |
|---|---:|---:|---:|
| `erf` (`[-4.0, 4.0]`) | 17.090 | 15.444 | **1.11x** |
| `erf` positive (`[0.01, 4.0]`) | 16.423 | 14.411 | **1.14x** |
| `erf` small (`[-0.49, 0.49]`, rational-only) | 8.539 | 7.273 | **1.17x** |
| `erfc` (`[-4.0, 4.0]`) | 16.779 | 14.923 | **1.12x** |
| `erf_inv` (`[-0.999, 0.999]`) | 13.494 | 11.397 | **1.18x** |
| `Normal::cdf` (`[-4.0, 4.0]`) | 17.308 | 16.097 | **1.08x** |
| `Normal::inverse_cdf` (`[0.001, 0.999]`) | 15.102 | 13.544 | **1.12x** |

### Complete Cost (Minimal Linked `no_std` Release Binary)
- **`size`:**
  - Upstream (`55dfea2`): `.text = 349,285`, `.data = 13,640`, `.bss = 3,578`, `dec = 366,503`
  - Backport (`1ca5e7b`): `.text = 350,901` (**+1,616 B**, +0.46%), `.data = 13,640`, `.bss = 1,962`, `dec = 366,503`
- **Undefined runtime helpers (`nm -u` diff):** 0 new symbols (empty diff).
- **Stack:** Leaf register-only `f64` locals (`z2`, `z4`, `p0..p3`, `q0..q2`); zero stack arrays or heap allocations.
- **Maintenance:** 1 file modified (`src/function/evaluate.rs`), `+127 / -3` lines (including `+35` lines of unit tests covering degrees `0..=15`), zero `unsafe`, zero new dependencies.
