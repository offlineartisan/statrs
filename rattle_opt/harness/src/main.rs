use statrs::distribution::{ContinuousCDF, LogNormal, Normal};
use statrs::function::{erf, evaluate, gamma};
use std::env;
use std::fs::File;
use std::hint::black_box;
use std::io::{BufWriter, Write};
use std::time::Instant;

unsafe extern "C" {
    fn statrs_rattle_poly5_base(
        zs_ptr: *const f64,
        zs_len: usize,
        coeff_ptr: *const f64,
        coeff_len: usize,
        out_ptr: *mut f64,
        out_len: usize,
    );
    fn statrs_rattle_poly5_opt(
        zs_ptr: *const f64,
        zs_len: usize,
        coeff_ptr: *const f64,
        coeff_len: usize,
        out_ptr: *mut f64,
        out_len: usize,
    );
    fn statrs_rattle_poly6_base(
        zs_ptr: *const f64,
        zs_len: usize,
        coeff_ptr: *const f64,
        coeff_len: usize,
        out_ptr: *mut f64,
        out_len: usize,
    );
    fn statrs_rattle_poly6_opt(
        zs_ptr: *const f64,
        zs_len: usize,
        coeff_ptr: *const f64,
        coeff_len: usize,
        out_ptr: *mut f64,
        out_len: usize,
    );
    fn statrs_rattle_poly7_base(
        zs_ptr: *const f64,
        zs_len: usize,
        coeff_ptr: *const f64,
        coeff_len: usize,
        out_ptr: *mut f64,
        out_len: usize,
    );
    fn statrs_rattle_poly7_opt(
        zs_ptr: *const f64,
        zs_len: usize,
        coeff_ptr: *const f64,
        coeff_len: usize,
        out_ptr: *mut f64,
        out_len: usize,
    );
    fn statrs_rattle_poly8_base(
        zs_ptr: *const f64,
        zs_len: usize,
        coeff_ptr: *const f64,
        coeff_len: usize,
        out_ptr: *mut f64,
        out_len: usize,
    );
    fn statrs_rattle_poly8_opt(
        zs_ptr: *const f64,
        zs_len: usize,
        coeff_ptr: *const f64,
        coeff_len: usize,
        out_ptr: *mut f64,
        out_len: usize,
    );
}

// Representative coefficient tables mirroring statrs erf.rs degrees 5, 6, 7, 8, 9, 10
const COEFF_DEG5: [f64; 6] = [
    -0.01148420944808239,
    0.05660398916634141,
    0.02561442423453852,
    -0.001476445779540072,
    -0.0005012075120464821,
    0.00001815482246000431,
];
const COEFF_DEG6: [f64; 7] = [
    -0.02989242569581702,
    0.04431400422493861,
    0.04433300643515176,
    0.01511138661982297,
    0.001841227739450378,
    0.00008379592279299094,
    0.0000008074750241898711,
];
const COEFF_DEG7: [f64; 8] = [
    0.003379167095512574,
    0.02116398216629888,
    0.04930268535432818,
    0.04221495738024196,
    0.01493346032843043,
    0.002190233099110356,
    0.0001279884166402627,
    0.000001598427481124912,
];
const COEFF_DEG8: [f64; 9] = [
    -0.02787580388317965,
    -0.04625202863074945,
    0.08875187049257824,
    0.2901841712611441,
    0.2994737743173131,
    0.1381373452010256,
    0.02916807549848394,
    0.002495071203121749,
    0.00005166088044710996,
];
const COEFF_DEG9: [f64; 10] = [
    1.0,
    -2.5090809287301226,
    2.495074957312346,
    -1.258495079801342,
    0.3426881010539582,
    -0.04885478791878103,
    0.003329086832959684,
    -0.0000856841625870593,
    0.000000438660395119742,
    -0.00000000011223344556,
];
const COEFF_DEG10: [f64; 11] = [
    -0.01563683563400148,
    0.03651879901511635,
    0.1558059782235449,
    0.1943782834303396,
    0.1149546148759429,
    0.03693242423438985,
    0.006753257863718602,
    0.0006943568961442471,
    0.0000379393372185374,
    0.000000948019725086812,
    0.000000007200422546123,
];

fn ulp_diff(a: f64, b: f64) -> u64 {
    if a.is_nan() && b.is_nan() {
        return 0;
    }
    if a == b {
        return 0;
    }
    let ai = a.to_bits() as i64;
    let bi = b.to_bits() as i64;
    let au = if ai < 0 { i64::MIN - ai } else { ai };
    let bu = if bi < 0 { i64::MIN - bi } else { bi };
    au.abs_diff(bu)
}

fn make_zs(n: usize) -> Vec<f64> {
    (0..n)
        .map(|i| -0.95 + 1.9 * (i as f64) / ((n - 1) as f64))
        .collect()
}

fn run_parity(expect_estrin: bool) {
    let zs = make_zs(4096);
    let mut base_out = vec![0.0_f64; zs.len()];
    let mut opt_out = vec![0.0_f64; zs.len()];

    type FfiFn = unsafe extern "C" fn(*const f64, usize, *const f64, usize, *mut f64, usize);
    let cases: [(&str, &[f64], FfiFn, FfiFn); 4] = [
        ("deg5", &COEFF_DEG5, statrs_rattle_poly5_base, statrs_rattle_poly5_opt),
        ("deg6", &COEFF_DEG6, statrs_rattle_poly6_base, statrs_rattle_poly6_opt),
        ("deg7", &COEFF_DEG7, statrs_rattle_poly7_base, statrs_rattle_poly7_opt),
        ("deg8", &COEFF_DEG8, statrs_rattle_poly8_base, statrs_rattle_poly8_opt),
    ];

    for (name, coeff, f_base, f_opt) in cases {
        unsafe {
            f_base(
                zs.as_ptr(),
                zs.len(),
                coeff.as_ptr(),
                coeff.len(),
                base_out.as_mut_ptr(),
                base_out.len(),
            );
            f_opt(
                zs.as_ptr(),
                zs.len(),
                coeff.as_ptr(),
                coeff.len(),
                opt_out.as_mut_ptr(),
                opt_out.len(),
            );
        }
        let mut max_ulp_vs_base = 0u64;
        let mut max_ulp_vs_opt = 0u64;
        let mut max_abs_base_vs_opt = 0.0_f64;
        let mut diff_vs_target = 0usize;
        let sc = coeff.iter().map(|c| c.abs()).fold(0.0_f64, f64::max);
        for (i, &z) in zs.iter().enumerate() {
            let nat = evaluate::polynomial(z, coeff);
            let ub = ulp_diff(nat, base_out[i]);
            let uo = ulp_diff(nat, opt_out[i]);
            let abs_bo = (base_out[i] - opt_out[i]).abs();
            max_ulp_vs_base = max_ulp_vs_base.max(ub);
            max_ulp_vs_opt = max_ulp_vs_opt.max(uo);
            max_abs_base_vs_opt = max_abs_base_vs_opt.max(abs_bo);
            let target_u = if expect_estrin { uo } else { ub };
            if target_u != 0 {
                diff_vs_target += 1;
            }
        }
        let regime_c_bound = 68.0 * (f64::EPSILON * 0.5625) * sc;
        println!(
            "parity {name}: native_vs_rattle_base_max_ulp={max_ulp_vs_base}, native_vs_rattle_opt_max_ulp={max_ulp_vs_opt}, rattle_base_vs_opt_max_abs={max_abs_base_vs_opt:.3e} (proved_bound={regime_c_bound:.3e})"
        );
        assert_eq!(
            diff_vs_target,
            0,
            "Expected 0 ULP parity between native statrs and rattle_{} for {name}",
            if expect_estrin { "opt" } else { "base" }
        );
        assert!(
            max_abs_base_vs_opt <= regime_c_bound,
            "Regime C forward error bound exceeded ({max_abs_base_vs_opt:.3e} > {regime_c_bound:.3e}) for {name}"
        );
    }
    println!("FFI PARITY OK (mode={})", if expect_estrin { "estrin" } else { "horner" });
}

fn dump_oracle(path: &str) {
    let f = File::create(path).expect("create oracle file");
    let mut w = BufWriter::new(f);
    writeln!(w, "kind,degree_or_fn,input_hex,output_hex,output_val").unwrap();

    // 1. evaluate::polynomial across degrees 5..10 on deterministic z grid
    let zs = make_zs(256);
    let poly_tables: [(&str, &[f64]); 6] = [
        ("poly5", &COEFF_DEG5),
        ("poly6", &COEFF_DEG6),
        ("poly7", &COEFF_DEG7),
        ("poly8", &COEFF_DEG8),
        ("poly9", &COEFF_DEG9),
        ("poly10", &COEFF_DEG10),
    ];
    for (name, coeff) in poly_tables {
        for &z in &zs {
            let y = evaluate::polynomial(z, coeff);
            writeln!(w, "poly,{name},{:016x},{:016x},{:.17e}", z.to_bits(), y.to_bits(), y).unwrap();
        }
    }

    // 2. erf and erfc across full interval table [-6.0, 27.0]
    let erf_xs: Vec<f64> = (0..512)
        .map(|i| -6.0 + 33.0 * (i as f64) / 511.0)
        .chain([0.0, 1e-15, 0.1, 0.2, 0.3, 0.4, 0.5, 0.74, 0.75, 1.24, 1.25, 2.25, 3.5, 5.25, 8.0, 11.5, 17.0, 24.0, 38.0, 60.0, 85.0, 109.0, 110.0])
        .collect();
    for &x in &erf_xs {
        let ye = erf::erf(x);
        writeln!(w, "fn,erf,{:016x},{:016x},{:.17e}", x.to_bits(), ye.to_bits(), ye).unwrap();
        let yc = erf::erfc(x);
        writeln!(w, "fn,erfc,{:016x},{:016x},{:.17e}", x.to_bits(), yc.to_bits(), yc).unwrap();
    }

    // 3. erf_inv and erfc_inv
    for i in 1..256 {
        let x = -0.999999 + 1.999998 * (i as f64) / 256.0;
        let yi = erf::erf_inv(x);
        writeln!(w, "fn,erf_inv,{:016x},{:016x},{:.17e}", x.to_bits(), yi.to_bits(), yi).unwrap();
        let p = 1e-12 + (2.0 - 2e-12) * (i as f64) / 256.0;
        let yci = erf::erfc_inv(p);
        writeln!(w, "fn,erfc_inv,{:016x},{:016x},{:.17e}", p.to_bits(), yci.to_bits(), yci).unwrap();
    }

    // 4. Normal::cdf, Normal::inverse_cdf, LogNormal::cdf, gamma::gamma
    let norm = Normal::new(0.0, 1.0).unwrap();
    let lnorm = LogNormal::new(0.0, 1.0).unwrap();
    for i in 0..256 {
        let x = -6.0 + 12.0 * (i as f64) / 255.0;
        let nc = norm.cdf(x);
        writeln!(w, "fn,normal_cdf,{:016x},{:016x},{:.17e}", x.to_bits(), nc.to_bits(), nc).unwrap();
        let p = 1e-9 + (1.0 - 2e-9) * (i as f64) / 255.0;
        let nic = norm.inverse_cdf(p);
        writeln!(w, "fn,normal_icdf,{:016x},{:016x},{:.17e}", p.to_bits(), nic.to_bits(), nic).unwrap();
        let lx = 0.01 + 10.0 * (i as f64) / 255.0;
        let lnc = lnorm.cdf(lx);
        writeln!(w, "fn,lognormal_cdf,{:016x},{:016x},{:.17e}", lx.to_bits(), lnc.to_bits(), lnc).unwrap();
        let gx = 0.1 + 15.0 * (i as f64) / 255.0;
        let gv = gamma::gamma(gx);
        writeln!(w, "fn,gamma,{:016x},{:016x},{:.17e}", gx.to_bits(), gv.to_bits(), gv).unwrap();
    }
    w.flush().unwrap();
    println!("Wrote oracle dump to {path}");
}

fn median_ns_per_elem(mut f: impl FnMut() -> f64, elems: usize, rounds: usize) -> f64 {
    for _ in 0..5 {
        black_box(f());
    }
    let mut times = Vec::with_capacity(rounds);
    for _ in 0..rounds {
        let t0 = Instant::now();
        black_box(f());
        let dt = t0.elapsed().as_nanos() as f64;
        times.push(dt / (elems as f64));
    }
    times.sort_by(|a, b| a.total_cmp(b));
    times[times.len() / 2]
}

const COEFF_DEG15: [f64; 16] = [
    1.25, -0.5, 0.75, -0.25, 0.125, -0.0625, 0.03125, -0.015625,
    0.0078125, -0.00390625, 0.001953125, -0.0009765625, 0.00048828125,
    -0.000244140625, 0.0001220703125, -0.00006103515625,
];

#[inline(never)]
fn bench_constlen(zs: &[f64], coeff: &'static [f64], iters: usize) -> f64 {
    let mut acc = 0.0;
    for _ in 0..iters {
        for &z in zs {
            acc += evaluate::polynomial(z, coeff);
        }
    }
    acc
}

macro_rules! bench_constlen_fixed {
    ($fn_name:ident, $coeff:ident) => {
        #[inline(never)]
        fn $fn_name(zs: &[f64], iters: usize) -> f64 {
            let mut acc = 0.0;
            for _ in 0..iters {
                for &z in zs {
                    acc += evaluate::polynomial(z, &$coeff);
                }
            }
            acc
        }
    };
}

macro_rules! bench_latency_fixed {
    ($fn_name:ident, $coeff:ident) => {
        #[inline(never)]
        fn $fn_name(n: usize) -> f64 {
            let mut z = 0.37_f64;
            for _ in 0..n {
                let y = evaluate::polynomial(z, &$coeff);
                z = 0.25 + 0.001 * y;
            }
            z
        }
    };
}

bench_constlen_fixed!(constlen_poly5, COEFF_DEG5);
bench_constlen_fixed!(constlen_poly6, COEFF_DEG6);
bench_constlen_fixed!(constlen_poly7, COEFF_DEG7);
bench_constlen_fixed!(constlen_poly8, COEFF_DEG8);
bench_constlen_fixed!(constlen_poly9, COEFF_DEG9);
bench_constlen_fixed!(constlen_poly10, COEFF_DEG10);
bench_constlen_fixed!(constlen_poly15, COEFF_DEG15);

bench_latency_fixed!(latency_poly5, COEFF_DEG5);
bench_latency_fixed!(latency_poly6, COEFF_DEG6);
bench_latency_fixed!(latency_poly7, COEFF_DEG7);
bench_latency_fixed!(latency_poly8, COEFF_DEG8);
bench_latency_fixed!(latency_poly9, COEFF_DEG9);
bench_latency_fixed!(latency_poly10, COEFF_DEG10);
bench_latency_fixed!(latency_poly15, COEFF_DEG15);

fn run_bench(label: &str, rounds: usize) {
    let n = 4096usize;
    let iters = 256usize;
    let lat_n = 262_144usize;
    let zs = make_zs(n);
    let mut out = vec![0.0_f64; n];

    let fixed_cases: [(&str, &'static [f64], fn(&[f64], usize) -> f64, fn(usize) -> f64); 7] = [
        ("poly5", &COEFF_DEG5, constlen_poly5, latency_poly5),
        ("poly6", &COEFF_DEG6, constlen_poly6, latency_poly6),
        ("poly7", &COEFF_DEG7, constlen_poly7, latency_poly7),
        ("poly8", &COEFF_DEG8, constlen_poly8, latency_poly8),
        ("poly9", &COEFF_DEG9, constlen_poly9, latency_poly9),
        ("poly10", &COEFF_DEG10, constlen_poly10, latency_poly10),
        ("poly15", &COEFF_DEG15, constlen_poly15, latency_poly15),
    ];

    println!("=== BENCH label={label} rounds={rounds} n={n} iters={iters} ===");
    for (name, c, f_const, f_lat) in fixed_cases {
        let c_slice = black_box(c);
        let ns_dyn = median_ns_per_elem(|| bench_constlen(&zs, c_slice, iters), n * iters, rounds);
        let ns_const = median_ns_per_elem(|| f_const(&zs, iters), n * iters, rounds);
        let ns_lat = median_ns_per_elem(|| f_lat(lat_n), lat_n, rounds);
        println!(
            "native_{name}_dyn_ns={ns_dyn:.3} native_{name}_constlen_ns={ns_const:.3} native_{name}_latency_ns={ns_lat:.3}"
        );
    }

    // Rattle FFI batch arms (degrees 5..8)
    type FfiFn = unsafe extern "C" fn(*const f64, usize, *const f64, usize, *mut f64, usize);
    let ffi_cases: [(&str, &[f64], FfiFn, FfiFn); 4] = [
        ("poly5", &COEFF_DEG5, statrs_rattle_poly5_base, statrs_rattle_poly5_opt),
        ("poly6", &COEFF_DEG6, statrs_rattle_poly6_base, statrs_rattle_poly6_opt),
        ("poly7", &COEFF_DEG7, statrs_rattle_poly7_base, statrs_rattle_poly7_opt),
        ("poly8", &COEFF_DEG8, statrs_rattle_poly8_base, statrs_rattle_poly8_opt),
    ];
    for (name, c, f_base, f_opt) in ffi_cases {
        let ns_base = median_ns_per_elem(
            || {
                for _ in 0..iters {
                    unsafe {
                        f_base(
                            zs.as_ptr(),
                            zs.len(),
                            c.as_ptr(),
                            c.len(),
                            out.as_mut_ptr(),
                            out.len(),
                        );
                    }
                }
                out[0]
            },
            n * iters,
            rounds,
        );
        let ns_opt = median_ns_per_elem(
            || {
                for _ in 0..iters {
                    unsafe {
                        f_opt(
                            zs.as_ptr(),
                            zs.len(),
                            c.as_ptr(),
                            c.len(),
                            out.as_mut_ptr(),
                            out.len(),
                        );
                    }
                }
                out[0]
            },
            n * iters,
            rounds,
        );
        println!("rattle_{name}_base_ns={ns_base:.3} rattle_{name}_opt_ns={ns_opt:.3}");
    }

    // End-to-end statrs functions: erf, erf_small, erf_pos, erfc, erf_inv, Normal::cdf, Normal::inverse_cdf
    let erf_xs: Vec<f64> = (0..n).map(|i| -4.0 + 8.0 * (i as f64) / ((n - 1) as f64)).collect();
    let erf_pos_xs: Vec<f64> = (0..n).map(|i| 0.01 + 3.99 * (i as f64) / ((n - 1) as f64)).collect();
    let erf_small_xs: Vec<f64> = (0..n).map(|i| -0.49 + 0.98 * (i as f64) / ((n - 1) as f64)).collect();
    let erf_inv_xs: Vec<f64> = (0..n).map(|i| -0.999 + 1.998 * (i as f64) / ((n - 1) as f64)).collect();
    let probs: Vec<f64> = (0..n).map(|i| 0.001 + 0.998 * (i as f64) / ((n - 1) as f64)).collect();
    let norm = Normal::new(0.0, 1.0).unwrap();

    let ns_erf = median_ns_per_elem(
        || {
            let mut acc = 0.0;
            for _ in 0..64 {
                for &x in &erf_xs {
                    acc += erf::erf(x);
                }
            }
            acc
        },
        n * 64,
        rounds,
    );
    let ns_erf_pos = median_ns_per_elem(
        || {
            let mut acc = 0.0;
            for _ in 0..64 {
                for &x in &erf_pos_xs {
                    acc += erf::erf(x);
                }
            }
            acc
        },
        n * 64,
        rounds,
    );
    let ns_erf_small = median_ns_per_elem(
        || {
            let mut acc = 0.0;
            for _ in 0..64 {
                for &x in &erf_small_xs {
                    acc += erf::erf(x);
                }
            }
            acc
        },
        n * 64,
        rounds,
    );
    let ns_erfc = median_ns_per_elem(
        || {
            let mut acc = 0.0;
            for _ in 0..64 {
                for &x in &erf_xs {
                    acc += erf::erfc(x);
                }
            }
            acc
        },
        n * 64,
        rounds,
    );
    let ns_erf_inv = median_ns_per_elem(
        || {
            let mut acc = 0.0;
            for _ in 0..64 {
                for &x in &erf_inv_xs {
                    acc += erf::erf_inv(x);
                }
            }
            acc
        },
        n * 64,
        rounds,
    );
    let ns_norm_cdf = median_ns_per_elem(
        || {
            let mut acc = 0.0;
            for _ in 0..64 {
                for &x in &erf_xs {
                    acc += norm.cdf(x);
                }
            }
            acc
        },
        n * 64,
        rounds,
    );
    let ns_norm_icdf = median_ns_per_elem(
        || {
            let mut acc = 0.0;
            for _ in 0..64 {
                for &p in &probs {
                    acc += norm.inverse_cdf(p);
                }
            }
            acc
        },
        n * 64,
        rounds,
    );

    println!(
        "e2e_erf_ns={ns_erf:.3} e2e_erf_pos_ns={ns_erf_pos:.3} e2e_erf_small_ns={ns_erf_small:.3} e2e_erfc_ns={ns_erfc:.3} e2e_erf_inv_ns={ns_erf_inv:.3} e2e_normal_cdf_ns={ns_norm_cdf:.3} e2e_normal_icdf_ns={ns_norm_icdf:.3}"
    );
}

fn main() {
    let args: Vec<String> = env::args().collect();
    match args.get(1).map(|s| s.as_str()) {
        Some("parity-horner") => run_parity(false),
        Some("parity-estrin") => run_parity(true),
        Some("dump") => {
            let path = args.get(2).expect("dump <path>");
            dump_oracle(path);
        }
        Some("bench") => {
            let label = args.get(2).map(|s| s.as_str()).unwrap_or("run");
            let rounds: usize = args.get(3).and_then(|s| s.parse().ok()).unwrap_or(25);
            run_bench(label, rounds);
        }
        _ => {
            eprintln!("Usage: statrs_rattle_harness [parity-horner|parity-estrin|dump <path>|bench <label> [rounds]]");
            std::process::exit(2);
        }
    }
}
