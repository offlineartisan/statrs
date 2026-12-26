#!/usr/bin/env python3
"""Independent accuracy and compatibility comparator for statrs evaluate::polynomial and erf/erfc.

Computes exact rational polynomial evaluation with Python's stdlib `fractions.Fraction`
(zero intermediate rounding error, single IEEE-754 rounding to f64) and compares both
upstream (Horner) and candidate (Estrin) dumps output-by-output.
"""
import csv
from fractions import Fraction
import math
import struct
import sys

COEFFS = {
    "poly5": [
        -0.01148420944808239,
        0.05660398916634141,
        0.02561442423453852,
        -0.001476445779540072,
        -0.0005012075120464821,
        0.00001815482246000431,
    ],
    "poly6": [
        -0.02989242569581702,
        0.04431400422493861,
        0.04433300643515176,
        0.01511138661982297,
        0.001841227739450378,
        0.00008379592279299094,
        0.0000008074750241898711,
    ],
    "poly7": [
        0.003379167095512574,
        0.02116398216629888,
        0.04930268535432818,
        0.04221495738024196,
        0.01493346032843043,
        0.002190233099110356,
        0.0001279884166402627,
        0.000001598427481124912,
    ],
    "poly8": [
        -0.02787580388317965,
        -0.04625202863074945,
        0.08875187049257824,
        0.2901841712611441,
        0.2994737743173131,
        0.1381373452010256,
        0.02916807549848394,
        0.002495071203121749,
        0.00005166088044710996,
    ],
    "poly9": [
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
    ],
    "poly10": [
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
    ],
}


def hex_to_f64(h: str) -> float:
    return struct.unpack(">d", bytes.fromhex(h))[0]


def ulp_diff(a: float, b: float) -> int:
    if math.isnan(a) and math.isnan(b):
        return 0
    if a == b:
        return 0
    ai = struct.unpack(">q", struct.pack(">d", a))[0]
    bi = struct.unpack(">q", struct.pack(">d", b))[0]
    au = (-(1 << 63) - ai) if ai < 0 else ai
    bu = (-(1 << 63) - bi) if bi < 0 else bi
    return abs(au - bu)


def exact_poly_frac(z: float, coeffs: list[float]) -> Fraction:
    zf = Fraction(z)
    acc = Fraction(0)
    for c in reversed(coeffs):
        acc = acc * zf + Fraction(c)
    return acc


def load_dump(path: str):
    rows = []
    with open(path, newline="") as f:
        for r in csv.DictReader(f):
            rows.append((r["kind"], r["degree_or_fn"], r["input_hex"], r["output_hex"]))
    return rows


def main():
    base_path, cand_path = sys.argv[1], sys.argv[2]
    base_rows = load_dump(base_path)
    cand_rows = load_dump(cand_path)
    assert len(base_rows) == len(cand_rows), "row count mismatch"

    by_group = {}
    for (k1, g1, ix1, ox1), (k2, g2, ix2, ox2) in zip(base_rows, cand_rows):
        assert (k1, g1, ix1) == (k2, g2, ix2)
        x = hex_to_f64(ix1)
        yb = hex_to_f64(ox1)
        yc = hex_to_f64(ox2)
        st = by_group.setdefault(
            g1,
            {
                "n": 0,
                "diff": 0,
                "max_ulp_bc": 0,
                "worst_bc": None,
                "max_ulp_b_ref": 0,
                "max_ulp_c_ref": 0,
                "closer": 0,
                "farther": 0,
                "has_ref": False,
            },
        )
        st["n"] += 1
        u_bc = ulp_diff(yb, yc)
        if u_bc > 0:
            st["diff"] += 1
        if u_bc > st["max_ulp_bc"] or (u_bc == st["max_ulp_bc"] and st["worst_bc"] is None):
            st["max_ulp_bc"] = u_bc
            st["worst_bc"] = (x, yb, yc, u_bc)

        ref_val = None
        if k1 == "poly":
            exact = exact_poly_frac(x, COEFFS[g1])
            ref_val = float(exact)
            err_b = abs(Fraction(yb) - exact)
            err_c = abs(Fraction(yc) - exact)
            st["has_ref"] = True
            st["max_ulp_b_ref"] = max(st["max_ulp_b_ref"], ulp_diff(yb, ref_val))
            st["max_ulp_c_ref"] = max(st["max_ulp_c_ref"], ulp_diff(yc, ref_val))
            if err_c < err_b:
                st["closer"] += 1
            elif err_c > err_b:
                st["farther"] += 1
        elif g1 == "erf":
            ref_val = math.erf(x)
            st["has_ref"] = True
            ub = ulp_diff(yb, ref_val)
            uc = ulp_diff(yc, ref_val)
            st["max_ulp_b_ref"] = max(st["max_ulp_b_ref"], ub)
            st["max_ulp_c_ref"] = max(st["max_ulp_c_ref"], uc)
            if uc < ub:
                st["closer"] += 1
            elif uc > ub:
                st["farther"] += 1
        elif g1 == "erfc":
            ref_val = math.erfc(x)
            st["has_ref"] = True
            ub = ulp_diff(yb, ref_val)
            uc = ulp_diff(yc, ref_val)
            st["max_ulp_b_ref"] = max(st["max_ulp_b_ref"], ub)
            st["max_ulp_c_ref"] = max(st["max_ulp_c_ref"], uc)
            if uc < ub:
                st["closer"] += 1
            elif uc > ub:
                st["farther"] += 1

    print(
        f"{'group':14s} {'n':>4s} {'diff':>5s} {'max_bc_ulp':>10s} {'base_ref_ulp':>12s} {'cand_ref_ulp':>12s} {'closer':>7s} {'farther':>7s}"
    )
    for g, st in by_group.items():
        bref = str(st["max_ulp_b_ref"]) if st["has_ref"] else "-"
        cref = str(st["max_ulp_c_ref"]) if st["has_ref"] else "-"
        cl = str(st["closer"]) if st["has_ref"] else "-"
        fa = str(st["farther"]) if st["has_ref"] else "-"
        print(
            f"{g:14s} {st['n']:4d} {st['diff']:5d} {st['max_ulp_bc']:10d} {bref:>12s} {cref:>12s} {cl:>7s} {fa:>7s}"
        )
        if st["worst_bc"] and st["max_ulp_bc"] > 0:
            x, yb, yc, u = st["worst_bc"]
            print(f"   worst {g}: x={x:.17e} base={yb:.17e} cand={yc:.17e} ulp={u}")


if __name__ == "__main__":
    main()
