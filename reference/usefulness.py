"""The usefulness gate: what do the sweeps show that a formula or a range table can't?

Run (from the repository root):
    nice uv run --with matplotlib python reference/usefulness.py [out dir]

Builds and runs `examples/sweep.rs` natively (one thread). Prints the numbers and saves plots in
the out dir (default: the scratch dir, never the repository).
"""

import json
import math
import subprocess
import sys
from pathlib import Path

from yamamura_ref import yt96

HERE = Path(__file__).resolve().parents[1]
OUT = Path(sys.argv[1] if len(sys.argv) > 1 else "usefulness")
OUT.mkdir(parents=True, exist_ok=True)

AR, HE, AS = (18, 39.948), (2, 4.002602), (33, 74.921595)
W = (74, 183.84, 6.306e28, 8.79, 3.0)
SI = (14, 28.0855, 4.994e28, 4.72, 1.5)


def run(lines):
    subprocess.run(["nice", "cargo", "build", "--release", "-j", "4", "--example", "sweep"], cwd=HERE, check=True, capture_output=True)
    exe = HERE / "target" / "release" / "examples" / "sweep"
    p = subprocess.run(["nice", str(exe)], input="\n".join(lines) + "\n", capture_output=True, text=True, check=True)
    return [json.loads(l) for l in p.stdout.splitlines()]


def line(ion, t, e, angle, n, seed=0, ck=1.0, recoils=1):
    return " ".join(str(x) for x in (*ion, t[0], t[1], t[2], t[3], t[4], ck, e, angle, n, seed, recoils))


def main():
    import matplotlib

    matplotlib.use("Agg")
    import matplotlib.pyplot as plt

    angles = list(range(0, 90, 5))
    ar = run([line(AR, W, 1000, a, 5000) for a in angles])
    he = run([line(HE, W, 1000, a, 5000) for a in angles])
    energies = [round(50 * (10000 / 50) ** (i / 11)) for i in range(12)]
    en = run([line(AR, W, e, 0, 5000) for e in energies])
    imp = run([line(AS, SI, e, 0, 5000, seed=1, recoils=0) for e in (1e4, 3e4, 1e5, 3e5)])

    for name, rows in (("Ar->W 1 keV", ar), ("He->W 1 keV", he)):
        y0 = rows[0]["Y"]
        best = max(rows, key=lambda r: r["Y"])
        print(f"{name} angle sweep: Y(0)={y0:.3f}  Y max {best['Y']:.3f}+-{best['Y_se']:.3f} at {best['angle']:.0f} deg"
              f"  ratio {best['Y'] / y0:.2f}  Y(85)={rows[-1]['Y']:.3f}")
        print("   " + "  ".join(f"{r['angle']:.0f}:{r['Y']:.2f}/{r['R_N']:.2f}" for r in rows))
    print("Ar->W energy sweep (Y RustBCA | Yamamura-Tawara 1996, Us 8.9 Q 0.72 W 2.14 s 2.8):")
    for r in en:
        print(f"   {r['E']:7.0f} eV  Y={r['Y']:.3f}+-{r['Y_se']:.3f}  YT={yt96(18, 39.948, 74, 183.84, 8.9, 0.72, 2.14, 2.8, r['E']):.3f}  R_N={r['R_N']:.3f}")
    print("As->Si implants:")
    for r in imp:
        # How far the histogram is from a Gaussian with the same Rp and dRp: the tail beyond Rp+2dRp
        # (2.3% for a Gaussian) and the peak position.
        h, hmax = r["hist"], r["hmax"]
        dx = hmax / 60
        peak = (h.index(max(h)) + 0.5) * dx
        deep = sum(c for i, c in enumerate(h) if (i + 0.5) * dx > r["Rp"] + 2 * r["dRp"]) / r["n_stopped"]
        print(f"   {r['E'] / 1e3:5.0f} keV  Rp={r['Rp'] / 10:.1f} nm dRp={r['dRp'] / 10:.1f} nm skew={r['skew']:+.2f}"
              f" lateral={r['lat'] / 10:.1f} nm  peak at {peak / 10:.1f} nm  beyond Rp+2dRp {100 * deep:.1f}% (Gaussian 2.3%)")

    fig, ax = plt.subplots(2, 2, figsize=(11, 8))
    for rows, lab in ((ar, "Ar"), (he, "He")):
        ax[0, 0].errorbar([r["angle"] for r in rows], [r["Y"] / rows[0]["Y"] for r in rows],
                          yerr=[r["Y_se"] / rows[0]["Y"] for r in rows], label=f"{lab} Y/Y(0)")
        ax[0, 1].plot([r["angle"] for r in rows], [r["R_N"] for r in rows], label=f"{lab} R_N")
    ax[0, 0].set_xlabel("angle from normal (deg)"); ax[0, 0].legend(); ax[0, 1].legend(); ax[0, 1].set_xlabel("angle")
    ax[1, 0].errorbar(energies, [r["Y"] for r in en], yerr=[r["Y_se"] for r in en], fmt="o", label="RustBCA")
    es = [50 * 1.05**i for i in range(110)]
    ax[1, 0].plot(es, [yt96(18, 39.948, 74, 183.84, 8.9, 0.72, 2.14, 2.8, e) for e in es], label="Yamamura-Tawara")
    ax[1, 0].set_xscale("log"); ax[1, 0].set_yscale("log"); ax[1, 0].legend(); ax[1, 0].set_title("Ar->W, normal")
    for r in imp:
        dx = r["hmax"] / 60
        xs = [(i + 0.5) * dx / 10 for i in range(60)]
        ax[1, 1].plot(xs, [c / r["n_stopped"] / (dx / 10) for c in r["hist"]], label=f"As {r['E'] / 1e3:.0f} keV")
        g = [math.exp(-0.5 * ((x * 10 - r["Rp"]) / r["dRp"]) ** 2) / (r["dRp"] / 10 * math.sqrt(2 * math.pi)) for x in xs]
        ax[1, 1].plot(xs, g, "k:", lw=0.8)
    ax[1, 1].set_xscale("log"); ax[1, 1].set_xlabel("depth (nm)"); ax[1, 1].legend()
    fig.tight_layout()
    fig.savefig(OUT / "usefulness.png", dpi=90)
    json.dump({"ar_angle": ar, "he_angle": he, "ar_energy": en, "as_si": imp}, open(OUT / "usefulness.json", "w"))
    print("plots:", OUT / "usefulness.png")


if __name__ == "__main__":
    main()
