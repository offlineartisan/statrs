#ifndef STATRS_RATTLE_H
#define STATRS_RATTLE_H

#include <stddef.h>

#ifdef __cplusplus
extern "C" {
#endif

/*
 * Proved Rattle C ABI kernels for statrs binary64 polynomial evaluation (degrees 5..8).
 *
 * Preconditions (for every function below):
 * - zs_ptr, coeff_ptr, out_ptr are non-NULL (when corresponding len > 0) and non-aliasing.
 * - zs_len == out_len.
 * - coeff_len == degree + 1 (6 for poly5, 7 for poly6, 8 for poly7, 9 for poly8).
 */

/* Degree-5 Horner (base) and Estrin (opt): coeff_len == 6, zs_len == out_len. */
void statrs_rattle_poly5_base(
    const double *zs_ptr, size_t zs_len,
    const double *coeff_ptr, size_t coeff_len,
    double *out_ptr, size_t out_len);

void statrs_rattle_poly5_opt(
    const double *zs_ptr, size_t zs_len,
    const double *coeff_ptr, size_t coeff_len,
    double *out_ptr, size_t out_len);

/* Degree-6 Horner (base) and Estrin (opt): coeff_len == 7, zs_len == out_len. */
void statrs_rattle_poly6_base(
    const double *zs_ptr, size_t zs_len,
    const double *coeff_ptr, size_t coeff_len,
    double *out_ptr, size_t out_len);

void statrs_rattle_poly6_opt(
    const double *zs_ptr, size_t zs_len,
    const double *coeff_ptr, size_t coeff_len,
    double *out_ptr, size_t out_len);

/* Degree-7 Horner (base) and Estrin (opt): coeff_len == 8, zs_len == out_len. */
void statrs_rattle_poly7_base(
    const double *zs_ptr, size_t zs_len,
    const double *coeff_ptr, size_t coeff_len,
    double *out_ptr, size_t out_len);

void statrs_rattle_poly7_opt(
    const double *zs_ptr, size_t zs_len,
    const double *coeff_ptr, size_t coeff_len,
    double *out_ptr, size_t out_len);

/* Degree-8 Horner (base) and Estrin (opt): coeff_len == 9, zs_len == out_len. */
void statrs_rattle_poly8_base(
    const double *zs_ptr, size_t zs_len,
    const double *coeff_ptr, size_t coeff_len,
    double *out_ptr, size_t out_len);

void statrs_rattle_poly8_opt(
    const double *zs_ptr, size_t zs_len,
    const double *coeff_ptr, size_t coeff_len,
    double *out_ptr, size_t out_len);

#ifdef __cplusplus
}
#endif

#endif /* STATRS_RATTLE_H */
