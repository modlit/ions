"""Reference values for the two Yamamura formulas, written to src/fixtures/yamamura.json.

Run (from the repository root):
    SUPPRESS_RUSTBCA_MATERIALS_WARNING=1 nice uv run --python \
        .venv/bin/python reference/yamamura_ref.py

- 1982 (Matsunami-Yamamura) form: upstream RustBCA scripts/formulas.py::yamamura, imported from
  the scratch checkout at the pinned commit.
- 1996 (Yamamura & Tawara) form: yt96 below, eqs. 15-22 of NIFS-DATA-23 (1995), the report the
  ADNDT 62, 149 (1996) paper was published from. Eq. 17 prints the alpha* branches with M1 >= M2
  and M1 <= M2 the other way round; the report's own worked example (He on Au, p. 12: alpha* =
  0.249 (48.75)^0.56 + 0.0035 (48.75)^1.5 = 3.37, Y = 0.140) and Fig. 1 use the 0.249 branch for
  M2/M1 > 1, which is what yt96 does. The worked example is kept as a check.
"""

import json
import math
import sys
from pathlib import Path

OUT = Path(__file__).resolve().parents[1] / "src" / "fixtures" / "yamamura.json"
RUSTBCA = "rustbca"


def yt96(z1, m1, z2, m2, us, q, w, s, e):
    eps = 0.03255 / (z1 * z2 * (z1 ** (2 / 3) + z2 ** (2 / 3)) ** 0.5) * m2 / (m1 + m2) * e
    sn = 3.441 * math.sqrt(eps) * math.log(eps + 2.718) / (1 + 6.355 * math.sqrt(eps) + eps * (6.882 * math.sqrt(eps) - 1.708))
    Sn = 84.78 * z1 * z2 / (z1 ** (2 / 3) + z2 ** (2 / 3)) ** 0.5 * m1 / (m1 + m2) * sn
    ke = 0.079 * (m1 + m2) ** 1.5 / (m1 ** 1.5 * m2 ** 0.5) * z1 ** (2 / 3) * z2 ** 0.5 / (z1 ** (2 / 3) + z2 ** (2 / 3)) ** 0.75
    eth = threshold(m1, m2, us)
    if m1 <= m2:
        a = 0.249 * (m2 / m1) ** 0.56 + 0.0035 * (m2 / m1) ** 1.5
    else:
        a = 0.088 * (m2 / m1) ** -0.15 + 0.165 * (m2 / m1)
    if e <= eth:
        return 0.0
    G = w / (1 + (m1 / 7) ** 3)
    return 0.042 * q * a / us * Sn / (1 + G * ke * eps**0.3) * (1 - math.sqrt(eth / e)) ** s


def threshold(m1, m2, us):
    gam = 4 * m1 * m2 / (m1 + m2) ** 2
    return us * (1 + 5.7 * m1 / m2) / gam if m1 <= m2 else 6.7 * us / gam


def main():
    sys.path.insert(0, RUSTBCA)
    from scripts.formulas import yamamura

    W = dict(Z=74.0, m=183.84, Es=8.9, Q=0.72)
    ions = {"Ar": dict(Z=18.0, m=39.948), "He": dict(Z=2.0, m=4.002602)}
    y82 = [{"ion": "Ar", "E": e, "Y": float(yamamura(ions["Ar"], W, e))} for e in (300.0, 500.0, 1000.0)]
    t96 = []
    for name, ion in ions.items():
        for e in (30.0, 100.0, 300.0, 500.0, 1000.0, 3000.0, 1e4, 1e5):
            t96.append({"ion": name, "E": e, "Y": yt96(ion["Z"], ion["m"], 74, 183.84, 8.9, 0.72, 2.14, 2.8, e),
                        "Eth": threshold(ion["m"], 183.84, 8.9)})
    # The report's worked example: He on Au at 1 keV, Q 1.08, Us 3.81, W 1.64, s 2.8 -> 0.140.
    ex = yt96(2, 4.002, 79, 195.1, 3.81, 1.08, 1.64, 2.8, 1000.0)
    print("1982:", [round(r["Y"], 4) for r in y82])
    print("1996 Ar:", [round(r["Y"], 3) for r in t96 if r["ion"] == "Ar"])
    print("1996 He:", [round(r["Y"], 4) for r in t96 if r["ion"] == "He"])
    print("worked example He->Au 1 keV:", round(ex, 4), "(report: 0.140)")
    OUT.write_text(json.dumps({"target": {"Z": 74, "m": 183.84, "Us": 8.9, "Q": 0.72, "W": 2.14, "s": 2.8},
                               "yamamura_1982": y82, "yamamura_tawara": t96,
                               "worked_example": {"z1": 2, "m1": 4.002, "z2": 79, "m2": 195.1, "us": 3.81, "q": 1.08,
                                                  "w": 1.64, "s": 2.8, "E": 1000.0, "Y": ex}}, indent=1) + "\n")


if __name__ == "__main__":
    main()
