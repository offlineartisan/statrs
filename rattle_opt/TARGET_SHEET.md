# Target Sheet: `statrs-dev/statrs`

## 1. Repository & Upstream Policy

- **Upstream URL:** `https://github.com/statrs-dev/statrs`
- **Fork URL:** `https://github.com/offlineartisan/statrs`
- **Base commit inspected:** `55dfea2` (`upstream/main`)
- **Root license:** `MIT` ([`LICENSE.md`](../LICENSE.md), `Copyright (c) 2016 Michael Ma`).
- **Per-file license headers on touched files:** None (inherits root `MIT` license from `Cargo.toml` and `LICENSE.md`). No copyleft dependencies or optional GPL flags exist. `rattle-opt` is permissive-compatible and kept strictly local until explicitly approved.
- **PR base branch:** `main` (verified from `git branch -r` and `.github/workflows/test.yml`).
- **Branch naming:** Feature/topic branches off `main` (e.g. `perf/estrin-polynomial-eval`); `README.md` encourages Conventional Commits.
- **Formatter & lint gates:**
  - `cargo fmt -- --check` (stable `rustfmt`)
  - `RUSTFLAGS="-Dwarnings" cargo clippy --all-targets`
  - `RUSTFLAGS="-Dwarnings" cargo test`
  - `cargo check --no-default-features --lib` (and bare-metal `no_std` target check)
- **Crate attributes & constraints (`src/lib.rs`, `Cargo.toml`):**
  - `#![forbid(unsafe_code)]` — zero `unsafe` allowed in `src/`.
  - `#![cfg_attr(not(feature = "std"), no_std)]` — all `src/function/` routines must compile and run in `no_std`.
  - Rust edition `2024`, MSRV `1.89.0`.
  - `src/function/erf.rs:675-677` explicitly notes avoiding `f64::mul_add` because it falls back to slow software FMA on targets without hardware FMA (e.g., baseline x86-64).
- **AI policy:** None (no `AI_POLICY.md` or `CONTRIBUTING.md`; `README.md` Contributing section focuses on precision checks via `prec` / `approx`, formatting, and tests).
- **Issue-first rule:** None.
- **Changelog / authorship rules:** `release-plz` manages releases; no manual changelog entry required on PRs.
- **Coding conventions:** Safe idiomatic Rust (`f64`, `&[f64]`), explicit edge-case handling (empty slice returns `0.0`, NaN/Inf propagation), `prec::assert_abs_diff_eq!` / `assert_eq!` in tests.
- **Work in flight (queried via `gh pr list --repo statrs-dev/statrs --state all --limit 25`):**
  - Open PRs `#483`–`#504` touch `src/distribution/*`, `src/statistics/*`, `src/stats_tests/*`, and `src/function/gamma.rs` (`#493`).
  - **Zero open or recent PRs touch `src/function/evaluate.rs` or `src/function/erf.rs`.**

## 2. Intended Execution Environments & Build Matrix

| Target / Preset | Hot-Path Backend | Compiler / Arch | Default FP Contraction | Stack Constraints | Verification Method |
|---|---|---|---|---|---|
| Linux x86-64 default (`cargo test --release`) | Portable pure-Rust `evaluate::polynomial` | `rustc 1.100.1` (LLVM, baseline `x86_64-unknown-linux-gnu`, SSE2, no FMA) | Off (Rust `*` + `+` never contracts into FMA) | Standard thread stack | **Run** (native, pinned CPU-0) |
| Linux x86-64 `no_std` (`--no-default-features`) | Same pure-Rust `evaluate::polynomial` | `rustc 1.100.1` (`x86_64-unknown-linux-gnu`) | Off | Embedded/alloc-optional | **Run** (`cargo test --no-default-features --lib function::evaluate`) / **Compiled** (`--lib`) |
| ARM64 Linux (`aarch64-unknown-linux-musl`) | Same pure-Rust `evaluate::polynomial` | `rustc 1.100.1` + `zig cc` linker + `qemu-aarch64-static` | Off (Rust `*` + `+` never contracts into FMA) | Standard thread stack | **Run** (correctness parity under QEMU; no ARM speed claims) |
| WebAssembly (`wasm32-unknown-unknown`) | Same pure-Rust `evaluate::polynomial` | `rustc 1.100.1` (`wasm32-unknown-unknown`) | Off | WASM linear stack | **Compiled only** (`cargo check --target wasm32-unknown-unknown --no-default-features --lib`) |
| Bare-metal ARM Cortex-M (`thumbv7em-none-eabi`) | Same pure-Rust `evaluate::polynomial` | `rustc 1.100.1` (`thumbv7em-none-eabi`) | Off | Small MCU stack | **Compiled only** (`cargo check --target thumbv7em-none-eabi --no-default-features --lib`) |
| macOS / Windows (`macos-latest`, `windows-latest`) | Same pure-Rust `evaluate::polynomial` | Upstream CI (`rustc stable`) | Off | Standard thread stack | **Not tested** locally |

## 3. Configuration Options

| Option | Default | Effect on output | Effect on speed or memory | Upstream tests that build it |
|---|---|---|---|---|
| `std` | Enabled (`default`) | None for `evaluate::polynomial` (pure `f64` arithmetic) | None for `evaluate::polynomial` | `cargo test` |
| `nalgebra` | Enabled (`default`) | None for `evaluate::polynomial` | None | `cargo test`, `cargo hack check --feature-powerset` |
| `rand` | Enabled (`default`) | None for `evaluate::polynomial` | None | `cargo test`, `cargo hack check --feature-powerset` |
| `kde` | Disabled | None for `evaluate::polynomial` | None | `cargo hack check --feature-powerset` |
| `--no-default-features` (`no_std`) | Non-default | Identical `evaluate::polynomial` output | Identical codegen | `no-std` and `wasm` CI jobs |
| `target-cpu=native` (optional user flag) | Disabled (baseline SSE2) | Identical (Rust does not contract `a * b + c`) | Faster SIMD/scheduling on AVX2 hosts | Tested as secondary matrix cell |

Default configuration (`cargo test --release` with default features on baseline `x86_64-unknown-linux-gnu`) is tested and benchmarked first.

## 4. Shipped-Build Impact Truth Table

- **`src/function/evaluate.rs` (`evaluate::polynomial`)**:
  - Executed unconditionally on **every** target, feature set, and backend (no BLAS/LAPACK/SIMD bypass exists).
  - Direct callers in `src/function/erf.rs`:
    - `erf_impl`: 28 calls across 14 rational approximations (`ERF_IMPL_AN..NN`, `ERF_IMPL_AD..ND`), slice lengths `4..=8` (degrees `3..=7`).
    - `erf_inv_impl`: 14 calls across 7 rational approximations (`ERF_INV_IMPL_AN..GN`, `ERF_INV_IMPL_AD..GD`), slice lengths `7..=11` (degrees `6..=10`).
  - Transitive callers:
    - `statrs::function::erf::{erf, erfc, erf_inv, erfc_inv}`
    - `statrs::distribution::Normal::{cdf, sf, inverse_cdf}` (`src/distribution/normal.rs`)
    - `statrs::distribution::LogNormal::{cdf, sf, inverse_cdf}` (`src/distribution/log_normal.rs`)
    - `statrs::distribution::Levy` (`src/distribution/levy.rs`)
    - `statrs::function::beta::temme` (`src/function/beta/temme.rs`)
  - Public API: `pub fn statrs::function::evaluate::polynomial(z: f64, coeff: &[f64]) -> f64`.
- **Callers seeing no change:** Distributions and functions that do not invoke `evaluate::polynomial` or `erf` (e.g., `Exp`, `Uniform`, `Gamma::pdf`, `ln_gamma`).

## 5. Numerical & Cross-Backend API Contract

- **Precision regime:** **Regime C** (algebraic equivalence over `ℚ` + `IsFinite` + explicit IEEE-754 binary64 forward rounding error bound via `Near`/`Estimate`, matching `statrs`'s `prec` tolerances).
- **Compatibility reference (frozen oracle):** Unmodified upstream `evaluate::polynomial` (Horner `coeff.iter().rev().fold(0.0, |acc, val| acc * z + val)`) plus unmodified `erf`, `erfc`, `erf_inv`, `erfc_inv`, `Normal::cdf`, `Normal::inverse_cdf` at `55dfea2`.
- **Independent accuracy reference:**
  - For `evaluate::polynomial(z, coeff)`: exact rational arithmetic in Python `fractions.Fraction` (converting IEEE-754 `f64` inputs losslessly via `Fraction(x)` and rounding the exact rational sum once to `f64`), giving a `0.5 ULP` exact reference independent of both Horner and Estrin.
  - For `erf` / `erfc`: high-precision 60-digit `decimal.Decimal` series/continued-fraction reference (cross-checked against `math.erf` / `math.erfc`).
- **Edge-case contract:**
  - Empty slice `&[]` returns `0.0`.
  - NaN/Inf coefficients and `z` values propagate identically to Horner for finite inputs; large `|z|` where intermediate `z^2` or `z^4` could overflow while trailing coefficients are `0.0` must be handled carefully (guard or Horner fallback when `z2` / `z4` is non-finite so `inf * 0.0 -> NaN` cannot spuriously trigger).
  - All existing `statrs` tests, including exact `assert_eq!` assertions in `src/function/erf.rs`, must pass unmodified.

## 6. Stack Frame Budget

- `evaluate::polynomial` is a leaf pure-`f64` function with zero heap allocation and zero stack arrays; stack usage is `0`–`16` bytes (register-only locals `z2`, `z4`, `p0..p4`, `q0..q2`).
- Must introduce zero new runtime helper symbols (verified by `nm` diff on minimal linked binary) and negligible linked `.text` growth (measured via `size`).

## 7. Role of Rattle on Each Target

- **x86-64 Linux (`rattle-opt` branch only):** Proved `#![total]` Rattle crates (`//base:statrs_base` Horner degree 5–8 and `//opt:statrs_opt` Estrin degree 5–8) reusing `@rattle_dsp_proofs//dsp_core::{add64, mul64, ExpAlgebra, Near, Estimate}`, proving exact algebraic equivalence `Estrin ≡ Horner` over `ℚ` and Regime C binary64 forward error bounds with 0 axioms and 0 `dsp_core` duplicates, plus C ABI shared library `libstatrs_rattle.so` and direct Rust FFI parity/benchmark harness.
- **Native Rust backport (`perf/estrin-polynomial-eval` branch):** Pure safe `no_std` Rust in `src/function/evaluate.rs` with zero Rattle files or dependencies. Rattle proofs cover the x86-64 Rattle kernels only, not the Rust backport.
