//! Provides functions that don't have a numerical solution and must
//! be solved computationally (e.g. evaluation of a polynomial)

/// Evaluates a polynomial at `z` with coefficients in ascending order of degree.
/// For example, `[3.0, -1.0, 2.0]` represents `3 - z + 2z^2`.
///
/// # Remarks
///
/// Returns `0.0` for an empty coefficient slice.
///
/// Estrin's scheme groups terms differently from Horner's method. When large
/// terms nearly cancel, the two results can differ greatly in relative terms.
/// For example, at `z = 1.0` with `[1.0, 1e16, -1e16]`, Estrin's scheme
/// gives `0.0` and Horner's method gives `1.0`.
#[inline(always)]
pub fn polynomial(z: f64, coeff: &[f64]) -> f64 {
    // Only Estrin's scheme needs the range check to keep nonzero z^2 and z^4
    // within the normal binary64 range.
    let az = z.abs();
    if coeff.len() > 2 && !(1e-70..=1e70).contains(&az) && az != 0.0 {
        return polynomial_horner(z, coeff);
    }

    // Use Estrin's scheme for common low-degree slices (covering all rational
    // approximations in `function::erf`, lengths 4..=11) to break Horner's
    // serial multiply-add latency chain without requiring hardware FMA.
    let res = match coeff {
        [] => return 0.0,
        // Keep Horner's initial 0.0 * z for signed zeros and non-finite z.
        &[c0] => return 0.0 * z + c0,
        &[c0, c1] => return (0.0 * z + c1) * z + c0,
        &[c0, c1, c2] => (c0 + z * c1) + (z * z) * c2,
        &[c0, c1, c2, c3] => (c0 + z * c1) + (z * z) * (c2 + z * c3),
        &[c0, c1, c2, c3, c4] => {
            let z2 = z * z;
            let z4 = z2 * z2;
            ((c0 + z * c1) + z2 * (c2 + z * c3)) + z4 * c4
        }
        &[c0, c1, c2, c3, c4, c5] => {
            let z2 = z * z;
            let z4 = z2 * z2;
            let p0 = c0 + z * c1;
            let p1 = c2 + z * c3;
            let p2 = c4 + z * c5;
            (p0 + z2 * p1) + z4 * p2
        }
        &[c0, c1, c2, c3, c4, c5, c6] => {
            let z2 = z * z;
            let z4 = z2 * z2;
            let p0 = c0 + z * c1;
            let p1 = c2 + z * c3;
            let p2 = c4 + z * c5;
            let q0 = p0 + z2 * p1;
            let q1 = p2 + z2 * c6;
            q0 + z4 * q1
        }
        &[c0, c1, c2, c3, c4, c5, c6, c7] => {
            let z2 = z * z;
            let z4 = z2 * z2;
            let p0 = c0 + z * c1;
            let p1 = c2 + z * c3;
            let p2 = c4 + z * c5;
            let p3 = c6 + z * c7;
            let q0 = p0 + z2 * p1;
            let q1 = p2 + z2 * p3;
            q0 + z4 * q1
        }
        &[c0, c1, c2, c3, c4, c5, c6, c7, c8] => {
            let z2 = z * z;
            let z4 = z2 * z2;
            let p0 = c0 + z * c1;
            let p1 = c2 + z * c3;
            let p2 = c4 + z * c5;
            let p3 = c6 + z * c7;
            let q0 = p0 + z2 * p1;
            let q1 = p2 + z2 * p3;
            q0 + z4 * (q1 + z4 * c8)
        }
        &[c0, c1, c2, c3, c4, c5, c6, c7, c8, c9] => {
            let z2 = z * z;
            let z4 = z2 * z2;
            let p0 = c0 + z * c1;
            let p1 = c2 + z * c3;
            let p2 = c4 + z * c5;
            let p3 = c6 + z * c7;
            let q0 = p0 + z2 * p1;
            let q1 = p2 + z2 * p3;
            q0 + z4 * (q1 + z4 * (c8 + z * c9))
        }
        &[c0, c1, c2, c3, c4, c5, c6, c7, c8, c9, c10] => {
            let z2 = z * z;
            let z4 = z2 * z2;
            let p0 = c0 + z * c1;
            let p1 = c2 + z * c3;
            let p2 = c4 + z * c5;
            let p3 = c6 + z * c7;
            let q0 = p0 + z2 * p1;
            let q1 = p2 + z2 * p3;
            let q2 = (c8 + z * c9) + z2 * c10;
            q0 + z4 * (q1 + z4 * q2)
        }
        _ => return polynomial_long(z, coeff),
    };

    // Retry with Horner if Estrin's regrouping overflowed intermediate
    // coefficient arithmetic to a non-finite value.
    if !res.is_finite() {
        return polynomial_horner(z, coeff);
    }
    res
}

#[cold]
#[inline(never)]
fn polynomial_horner(z: f64, coeff: &[f64]) -> f64 {
    coeff.iter().rev().fold(0_f64, |acc, &val| acc * z + val)
}

#[inline(never)]
fn polynomial_long(z: f64, coeff: &[f64]) -> f64 {
    let z2 = z * z;
    let z4 = z2 * z2;
    let (chunks, rem) = coeff.as_chunks::<4>();
    let mut acc = rem.iter().rev().fold(0_f64, |acc, &val| acc * z + val);
    for &[c0, c1, c2, c3] in chunks.iter().rev() {
        let block = (c0 + z * c1) + z2 * (c2 + z * c3);
        acc = acc * z4 + block;
    }
    if !acc.is_finite() {
        return polynomial_horner(z, coeff);
    }
    acc
}

#[rustfmt::skip]
#[cfg(test)]
mod tests {

    // these tests probably could be more robust
    #[test]
    fn test_polynomial() {
        let empty: [f64; 0] = [];
        assert_eq!(super::polynomial(2.0, &empty), 0.0);

        let zero = [0.0];
        assert_eq!(super::polynomial(2.0, &zero), 0.0);

        let mut coeff = [1.0, 0.0, 5.0];
        assert_eq!(super::polynomial(2.0, &coeff), 21.0);

        coeff = [-5.0, -2.0, 3.0];
        assert_eq!(super::polynomial(2.0, &coeff), 3.0);
        assert_eq!(super::polynomial(-2.0, &coeff), 11.0);

        let large_coeff = [-1.35e3, 2.5e2, 8.0, -4.0, 1e2, 3.0];
        assert_eq!(super::polynomial(5.0, &large_coeff), 71475.0);
        assert_eq!(super::polynomial(-5.0, &large_coeff), 51225.0);

        coeff = [f64::INFINITY, -2.0, 3.0];
        assert_eq!(super::polynomial(2.0, &coeff), f64::INFINITY);
        assert_eq!(super::polynomial(-2.0, &coeff), f64::INFINITY);

        coeff = [f64::NEG_INFINITY, -2.0, 3.0];
        assert_eq!(super::polynomial(2.0, &coeff), f64::NEG_INFINITY);
        assert_eq!(super::polynomial(-2.0, &coeff), f64::NEG_INFINITY);

        coeff = [f64::NAN, -2.0, 3.0];
        assert!(super::polynomial(2.0, &coeff).is_nan());
        assert!(super::polynomial(-2.0, &coeff).is_nan());
    }

    #[test]
    fn test_polynomial_signed_zero_matches_horner() {
        for z in [2.0, -2.0, 0.0, -0.0] {
            for coeff in [&[-0.0][..], &[-0.0, -0.0], &[-0.0, 0.0]] {
                assert_eq!(
                    super::polynomial(z, coeff).to_bits(),
                    super::polynomial_horner(z, coeff).to_bits(),
                    "z={z}, coeff={coeff:?}"
                );
            }
        }
    }

    #[test]
    fn test_polynomial_degrees_match_horner() {
        let horner = |z: f64, coeff: &[f64]| {
            coeff.iter().rev().fold(0_f64, |acc, &val| acc * z + val)
        };
        let all_coeffs: [f64; 16] = [
            1.25, -0.5, 0.75, -0.25, 0.125, -0.0625, 0.03125, -0.015625,
            0.0078125, -0.00390625, 0.001953125, -0.0009765625, 0.5, -0.25, 0.125, -0.0625,
        ];
        // Dyadic z values give exact binary64 results across every degree 0..=15.
        for len in 0..=all_coeffs.len() {
            let c = &all_coeffs[..len];
            for &z in &[-2.0, -0.5, 0.0, 0.5, 1.0, 2.0] {
                assert_eq!(
                    super::polynomial(z, c),
                    horner(z, c),
                    "exact mismatch at len={len}, z={z}"
                );
            }
            // Compare with Horner on these non-dyadic sample points.
            for &z in &[-0.9, -0.37, 0.13, 0.73, 1.41] {
                let got = super::polynomial(z, c);
                let expected = horner(z, c);
                let tol = 4.0 * f64::EPSILON * expected.abs().max(1.0);
                assert!(
                    (got - expected).abs() <= tol,
                    "approx mismatch at len={len}, z={z}: got={got}, expected={expected}"
                );
            }
        }
    }

    #[test]
    fn test_polynomial_extreme_and_non_finite_z_match_horner() {
        let horner = |z: f64, coeff: &[f64]| {
            coeff.iter().rev().fold(0_f64, |acc, &val| acc * z + val)
        };

        // Extreme finite z where naive z^2 / z^4 precomputation would overflow or underflow.
        let c_hi = [1.0, 1.0, 1e-300];
        assert_eq!(super::polynomial(1e200, &c_hi), horner(1e200, &c_hi));

        let c_lo = [0.0, 0.0, 1e300];
        assert_eq!(super::polynomial(1e-200, &c_lo), horner(1e-200, &c_lo));

        let mut c_long = [0.0; 12];
        c_long[0] = 1.0;
        c_long[1] = 1.0;
        c_long[2] = 1e-300;
        assert_eq!(super::polynomial(1e100, &c_long), horner(1e100, &c_long));

        // Non-finite z preserves Horner semantics for short slices as well.
        for &z in &[f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
            assert_eq!(super::polynomial(z, &[]), 0.0);
            assert!(super::polynomial(z, &[1.0]).is_nan());
            let got2 = super::polynomial(z, &[1.0, 2.0]);
            let exp2 = horner(z, &[1.0, 2.0]);
            assert_eq!(got2.is_nan(), exp2.is_nan());
            if !exp2.is_nan() {
                assert_eq!(got2, exp2);
            }
        }
    }

    #[test]
    fn test_polynomial_coefficient_overflow_falls_back_to_horner() {
        let horner = |z: f64, coeff: &[f64]| {
            coeff.iter().rev().fold(0_f64, |acc, &val| acc * z + val)
        };

        // At z = 1.0, Estrin evaluates c0 + z * c1 = 2e308 -> inf even though
        // Horner cancels c1 + c2 first and stays finite (1e308). Zero-padding
        // exercises every inline Estrin arm (3..=11) and `polynomial_long` (12..=16).
        let mut padded = [0.0; 16];
        padded[0] = 1e308;
        padded[1] = 1e308;
        padded[2] = -1e308;
        for len in 3..=padded.len() {
            let c = &padded[..len];
            assert_eq!(
                super::polynomial(1.0, c),
                1e308,
                "overflow fallback mismatch at len={len}"
            );
            assert_eq!(super::polynomial(1.0, c), horner(1.0, c));
        }
        assert_eq!(super::polynomial(0.5, &padded[..3]), 1.25e308);

        // Overflow inside a higher Estrin block / later `polynomial_long` chunk.
        let mut shifted = [0.0; 16];
        shifted[4] = 1e308;
        shifted[5] = 1e308;
        shifted[6] = -1e308;
        for &len in &[7, 8, 11, 12, 16] {
            let c = &shifted[..len];
            assert_eq!(super::polynomial(1.0, c), horner(1.0, c));
        }

        // Opposite-sign Estrin overflows that would cancel to NaN without fallback.
        let c_neg_inf = [1e308, 1e308, -1e308, -1e308];
        assert_eq!(
            super::polynomial(1.0, &c_neg_inf),
            horner(1.0, &c_neg_inf)
        );
        let c_zero = [0.0, 1e308, -1e307];
        assert_eq!(super::polynomial(10.0, &c_zero), horner(10.0, &c_zero));
    }
}
