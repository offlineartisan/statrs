> **AI disclosure:** AI agents wrote this patch, its tests and this description, working under my direction.

Callers of `statrs::function::evaluate::polynomial` get 1.55x-2.53x faster dynamic evaluation and 1.91x-4.66x faster fixed-slice evaluation. Serial evaluation latency drops by 2.00x-2.51x, and downstream `erf`, `erfc`, `erf_inv`, `Normal::cdf`, and `Normal::inverse_cdf` run 1.08x-1.18x faster.

## What users get

Benchmark setup: Linux x86-64 on an AMD Ryzen 9 7900X3D, pinned to CPU-0 with `taskset -c 0`, `rustc 1.100.1`, default `cargo build --release` targeting baseline `x86_64-unknown-linux-gnu` (SSE2) with default features (`std,nalgebra,rand`). Each cell reports the median of 25 rounds after 5 warm-up rounds over 4,096 inputs.

| Workload | Before (ns/elem) | After (ns/elem) | Speedup |
|---|---:|---:|---:|
| `evaluate::polynomial` deg 5 (fixed slice) | 4.450 | 1.208 | 3.68x |
| `evaluate::polynomial` deg 6 (fixed slice) | 4.492 | 0.963 | 4.66x |
| `evaluate::polynomial` deg 7 (fixed slice) | 4.422 | 1.549 | 2.85x |
| `evaluate::polynomial` deg 8 (fixed slice) | 4.558 | 1.833 | 2.49x |
| `evaluate::polynomial` deg 9 (fixed slice) | 4.725 | 1.862 | 2.54x |
| `evaluate::polynomial` deg 10 (fixed slice) | 5.216 | 2.734 | 1.91x |
| `evaluate::polynomial` deg 5-10 (dynamic slice) | 4.406-5.209 | 1.787-3.364 | 1.55x-2.53x |
| `evaluate::polynomial` deg 5-10 (serial latency) | 8.801-15.090 | 4.392-6.353 | 2.00x-2.38x |
| `evaluate::polynomial` deg 15 (dynamic / fixed / latency) | 7.246 / 7.246 / 21.237 | 5.165 / 5.409 / 8.458 | 1.40x / 1.34x / 2.51x |
| `erf` (`[-4.0, 4.0]`) | 17.090 | 15.444 | 1.11x |
| `erf` (`[0.01, 4.0]`) | 16.423 | 14.411 | 1.14x |
| `erf` (`[-0.49, 0.49]`, rational-only branch) | 8.539 | 7.273 | 1.17x |
| `erfc` (`[-4.0, 4.0]`) | 16.779 | 14.923 | 1.12x |
| `erf_inv` (`[-0.999, 0.999]`) | 13.494 | 11.397 | 1.18x |
| `Normal::cdf` (`[-4.0, 4.0]`) | 17.308 | 16.097 | 1.08x |
| `Normal::inverse_cdf` (`[0.001, 0.999]`) | 15.102 | 13.544 | 1.12x |

No workload regressed in the benchmark matrix. Distributions and functions that do not call `evaluate::polynomial` or `erf` (`Exp`, `Uniform`, `Gamma::pdf`, `ln_gamma`) see no change.

Cost on a minimal linked `no_std` release binary calling `evaluate::polynomial`, `erf`, and `erf_inv`:
- Linked `.text`: 349,285 bytes -> 350,901 bytes (+1,616 bytes, +0.46%). Total `size` stays 366,503 bytes.
- New runtime helpers (`nm -u` diff): 0.
- Stack: register-only `f64` locals, with no stack arrays or heap allocations.
- Code: 1 file (`src/function/evaluate.rs`), +127 / -3 lines including +35 lines of unit tests, zero `unsafe`, `no_std` compatible.

## What changed

- `src/function/evaluate.rs`:
  - Replaced the reverse Horner fold in `evaluate::polynomial` with `#[inline(always)]` Estrin evaluation for slice lengths `0..=11` (degrees `0..=10`). This covers all 42 calls in `src/function/erf.rs` (`ERF_IMPL_*` lengths 4..=8 and `ERF_INV_IMPL_*` lengths 7..=11) and transitive callers in `src/distribution/{normal,log_normal,levy}.rs` and `src/function/beta/temme.rs`.
  - Uses plain `f64` `*` and `+` without `f64::mul_add`. This matches `src/function/erf.rs` and avoids slow software FMA on baseline x86-64.
  - Moved lengths `> 11` into `#[inline(never)] fn polynomial_long` using 4-coefficient `as_chunks::<4>()` Estrin blocks. Fixed-length `len <= 11` call sites inline to straight-line code with no call or jump-table overhead.
  - Added `test_polynomial_degrees_match_horner` covering lengths `0..=15` against Horner on exact dyadic and non-dyadic inputs.

## Testing

Estrin reorders floating-point operations relative to Horner, so outputs can differ by a few ULPs. We compared 3,624 deterministic outputs against both the previous Horner code and independent references. The independent references use exact Python `fractions.Fraction` for `polynomial`, plus `math.erf` and `math.erfc` for `erf` and `erfc`:
- `erf` (535 inputs): 2 outputs differ by 1 ULP from previous. Max error vs `math.erf` stays 1 ULP (2 closer, 0 farther). Worst diff: `x = -5.10763209393346074e-01`, before `-5.29907316535766948e-01`, after `-5.29907316535767059e-01`.
- `erfc` (535 inputs): 2 outputs differ by 1 ULP from previous. Max error vs `math.erfc` stays 2 ULP (1 closer, 1 farther). Worst diff: `x = 8.45401174168297409e-01`, before `2.31861356605100100e-01`, after `2.31861356605100127e-01`.
- `erf_inv` (255 inputs): 13 outputs differ by at most 1 ULP.
- `erfc_inv` (255 inputs): 10 outputs differ by at most 1 ULP.
- `Normal::cdf` (256 inputs): 2 outputs differ by 1 ULP.
- `Normal::inverse_cdf` (256 inputs): 11 outputs differ by at most 2 ULP.
- `LogNormal::cdf` (256 inputs): 2 outputs differ by 1 ULP.
- `evaluate::polynomial` deg 5-10 (256 inputs each in `[-0.95, 0.95]`): max absolute diff `<= 3.33e-16`. Near a degree-8 zero crossing at `x = -0.68176470588235294`, the relative diff reaches 256 ULP against `6.7e-5` (absolute diff `3.47e-18`).

Target and suite coverage:
- Linux x86-64 default features (`run`): `cargo fmt -- --check`, `RUSTFLAGS="-Dwarnings" cargo clippy --all-targets`, `RUSTFLAGS="-Dwarnings" cargo test --release` (837 unit tests and 195 doctests passed, 0 failed). All existing `assert_eq!` tests in `erf.rs` pass unmodified.
- Linux x86-64 `no_std` (`compiled only`): `cargo check --no-default-features --lib`.
- WebAssembly `wasm32-unknown-unknown` `no_std` (`compiled only`): `cargo check --target wasm32-unknown-unknown --no-default-features --lib`.
- ARM Cortex-M `thumbv7em-none-eabi` `no_std` (`compiled only`): `cargo check --target thumbv7em-none-eabi --no-default-features --lib`.
- ARM64 Linux `aarch64-unknown-linux-musl` under `qemu-aarch64-static` (`run`, correctness only, no ARM speed claims): `cargo test --release --target aarch64-unknown-linux-musl --lib -- function::evaluate function::erf distribution::normal` (22/22 passed).
- macOS and Windows (`not tested` locally).

## Proof

> **Proof scope:** the proofs cover our separate Rattle kernels, not this patch.

Separate `#![total]` x86-64 Rattle crates (`statrs_base` Horner and `statrs_opt` Estrin for degrees 5-8) prove algebraic equivalence (`Estrin == Horner` over the rationals) with 0 axioms. They also prove binary64 forward rounding bounds (`<= 32/42/53/68 * ulp(binary64) * sc` for `|z| <= 1`, `|c_i| <= sc`). The Rattle proof branch is currently kept locally and not yet published.
