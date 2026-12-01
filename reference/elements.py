"""Checks data/elements.csv and writes public/ions/elements.json for the page.

Run (from the repository root): uv run python reference/elements.py

For each target row the number density n (atoms/A^3) must be within 1% of rho N_A / m, with rho
from the cited density source. Every src_* key must appear in data/sources.md.
"""

import csv
import json
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[3]
DATA = ROOT / "apps" / "ions" / "data"
OUT = ROOT / "public" / "ions" / "elements.json"
NA = 0.602214076  # Avogadro's number x 1e-24, so g/cm^3 / amu -> atoms/A^3


def num(s):
    return float(s) if s else None


def main():
    sources = (DATA / "sources.md").read_text()
    rows, bad = [], []
    for r in csv.DictReader(open(DATA / "elements.csv")):
        for k, v in r.items():
            if k.startswith("src_") and v and f"`{v}`" not in sources:
                bad.append(f"{r['symbol']}: source {v} not in sources.md")
        e = {"symbol": r["symbol"], "name": r["name"], "Z": int(r["Z"]), "m": float(r["m_amu"]),
             "target": r["target_ok"] == "1"}
        if e["target"]:
            rho, n = float(r["rho_gcc"]), float(r["n_A3"])
            want = rho * NA / e["m"]
            if abs(n / want - 1) > 0.01:
                bad.append(f"{r['symbol']}: n {n} vs rho N_A / m = {want:.5f}")
            e.update(n=n, Es=float(r["Es_eV"]), Ec=float(r["Ec_eV"]), rho=rho)
            if r["Q"]:
                e.update(Us=float(r["Us_eV"]), Q=float(r["Q"]), W=float(r["W"]), s=float(r["s"]))
        rows.append(e)
    if bad:
        print("\n".join(bad))
        sys.exit(1)
    OUT.parent.mkdir(parents=True, exist_ok=True)
    OUT.write_text(json.dumps(rows, separators=(",", ":")) + "\n")
    print(f"{len(rows)} elements, {sum(e['target'] for e in rows)} targets -> {OUT.relative_to(ROOT)}")


if __name__ == "__main__":
    main()
