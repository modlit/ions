"""The B in Si gate: is measured electronic stopping a constant multiple of RustBCA's?

Run (from the repository root):
    uv run python reference/stopping_check.py <StoppingPower.csv from the IAEA database>

The CSV is the IAEA Electronic Stopping Power Database download (version 2026-09,
https://nds.iaea.org/stopping, "Download data"). It is read, not redistributed.

RustBCA's LOW_ENERGY_NONLOCAL mode uses Lindhard-Scharff stopping (src/material.rs):
S = ck * 1.212 Z1^(7/6) Z2 / (Z1^(2/3) + Z2^(2/3))^(3/2) * sqrt(E/M1) eV A^2, E in eV, M1 in amu.
The rule (spec): over 10-200 keV the ratio measured / LS must stay within +-10% of one constant.
Only measured data sets are used; the database's SRIM2013 rows are a calculation and are left out.
"""

import csv
import math
import sys
from collections import defaultdict

NA = 6.02214076e23
M_SI = 28.0855


def s_ls(z1, z2, e_ev, m1):
    return 1.212 * z1 ** (7 / 6) * z2 / (z1 ** (2 / 3) + z2 ** (2 / 3)) ** 1.5 * math.sqrt(e_ev / m1)  # eV A^2


def main(path):
    sets = defaultdict(list)
    for r in csv.DictReader(open(path, encoding="utf-8", errors="replace")):
        if r["projectile_name"] != "B" or r["target_name"] != "Si" or r["ref_id"].startswith("SRIM"):
            continue
        assert r["energy_unit"] == "MeV/u" and r["stopping_unit"] == "MeV/(mg/cm2)", r
        m1 = float(r["ion_isotope"])
        e = float(r["energy"]) * 1e6 * m1  # eV
        if not 1e4 <= e <= 2e5:
            continue
        s_meas = float(r["stopping_power"]) * 1e9 * M_SI / NA * 1e16  # eV A^2
        sets[r["ref_id"]].append((e, s_meas / s_ls(5, 14, e, m1), r["citation_reference"]))
    ratios = []
    for ref, pts in sorted(sets.items()):
        print(f"{ref}: {pts[0][2]}")
        for e, q, _ in sorted(pts):
            print(f"   {e / 1e3:6.1f} keV  measured/LS = {q:.3f}")
            ratios.append(q)
    lo, hi = min(ratios), max(ratios)
    c = 2 * lo * hi / (lo + hi)  # the constant that makes the worst deviation equal on both sides
    dev = (hi - lo) / (hi + lo)
    print(f"{len(ratios)} measured points, 10-200 keV: ratio {lo:.3f} to {hi:.3f}; best single constant {c:.3f}, "
          f"worst deviation +-{100 * dev:.1f}% -> gate {'PASS' if dev <= 0.10 else 'FAIL'} (needs +-10%)")


if __name__ == "__main__":
    main(sys.argv[1])
