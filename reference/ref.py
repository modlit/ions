"""Reference sputtering yields and reflection coefficients from upstream RustBCA's Python module.

Run (from the repository root):
    nice uv run --python .venv/bin/python \
        reference/ref.py

Each case runs in its own subprocess with RAYON_NUM_THREADS=1 and LIBRUSTBCA_SEED=<seed>, because
upstream reads the seed from the environment. Writes src/fixtures/upstream.json.
See README.md here for how the module is built at the pinned commit.
"""

import json
import os
import subprocess
import sys
from pathlib import Path

COMMIT = "51bee889956147e3287491d0c68957967235a33c"
OUT = Path(__file__).resolve().parents[1] / "src" / "fixtures" / "upstream.json"

AR = {"Z": 18.0, "m": 39.948, "Ec": 1.0, "Es": 0.0}
HE = {"Z": 2.0, "m": 4.002602, "Ec": 1.0, "Es": 0.0}
W = {"Z": 74.0, "m": 183.84, "n": 6.306e28, "Es": 8.79, "Eb": 0.0, "Ec": 3.0}
W_PIN = dict(W, Es=8.9)


def cases():
    out = [("readme_pin", AR, W_PIN, 1000.0, 0.0, 10000, 0)]
    for e in (300.0, 500.0, 1000.0):
        for seed in (0, 1):
            out.append((f"ar_w_{int(e)}_s{seed}", AR, W, e, 0.0, 2000, seed))
    for e in (300.0, 1000.0, 3000.0):
        for seed in (0, 1):
            out.append((f"he_w_{int(e)}_s{seed}", HE, W, e, 0.0, 2000, seed))
    out.append(("ar_w_1000_60deg", AR, W, 1000.0, 60.0, 2000, 0))
    out.append(("ar_w_20_zero", AR, W, 20.0, 0.0, 2000, 0))
    return out


def child(spec):
    from libRustBCA import reflection_coefficient, sputtering_yield

    ion, target, e, angle, n = spec["ion"], spec["target"], spec["E"], spec["angle"], spec["N"]
    y = sputtering_yield(ion, target, e, angle, n)
    rn, re = reflection_coefficient(ion, target, e, angle, n)
    print(json.dumps({"Y": y, "R_N": rn, "R_E": re}))


def main():
    rows = []
    for cid, ion, target, e, angle, n, seed in cases():
        spec = {"ion": ion, "target": target, "E": e, "angle": angle, "N": n}
        env = dict(os.environ, RAYON_NUM_THREADS="1", LIBRUSTBCA_SEED=str(seed))
        p = subprocess.run([sys.executable, __file__, json.dumps(spec)], env=env, capture_output=True, text=True, check=True)
        r = json.loads(p.stdout)
        rows.append({
            "id": cid,
            "ion": {"Z": ion["Z"], "m": ion["m"]},
            "target": {"Z": target["Z"], "m": target["m"], "n_m3": target["n"], "Es": target["Es"], "Ec": target["Ec"]},
            "E": e, "angle": angle, "N": n, "seed": seed, **r,
        })
        print(f"{cid:18s} Y={r['Y']:.4f} R_N={r['R_N']:.4f} R_E={r['R_E']:.6f}", flush=True)
    pin = rows[0]
    print("README pin:", "Y_ok", pin["Y"] == 1.0291, "RN_ok", pin["R_N"] == 0.3297,
          "RE_ok", abs(pin["R_E"] - 0.09767736052353852) < 1e-12)
    OUT.parent.mkdir(parents=True, exist_ok=True)
    OUT.write_text(json.dumps({"commit": COMMIT, "cases": rows}, indent=1) + "\n")


if __name__ == "__main__":
    if len(sys.argv) > 1:
        child(json.loads(sys.argv[1]))
    else:
        main()
