"""Implant profiles in amorphous Si from upstream RustBCA's command-line program (0D geometry).

Run (from the repository root):
    nice uv run --python .venv/bin/python \
        reference/implant_ref.py <path to the RustBCA binary built at the pinned commit>

Writes src/fixtures/implant.json: Rp, dRp (population sd), skewness and lateral sd (of y)
in angstroms, over the incident ions that stopped in the target.

Seeding: the CLI seeds one ChaCha8 RNG per worker from options.seed and calls
set_stream(chunk_index * chunk_size + particle_index) per ion (src/physics.rs). With one chunk
that is set_stream(ion index), the same as the wrapper. The start differs: the CLI ion starts at
x = 0 with the direction given here, the wrapper's at x = -energy_barrier_thickness, so the
histories are not identical and the tests compare moments with a tolerance.
"""

import json
import math
import os
import statistics as st
import subprocess
import sys
import tempfile
from pathlib import Path

OUT = Path(__file__).resolve().parents[1] / "src" / "fixtures" / "implant.json"
SI = dict(Z=14, m=28.0855, Es=4.72, Ec=1.5, n=0.04994)
DIR = (0.9999, 0.0141)  # near-normal, as the spike used; angle = atan2(0.0141, 0.9999)
N, SEED = 5000, 1


def toml(name, z1, m1, e, ck):
    return f'''[options]
name = "{name}_"
num_threads = 1
num_chunks = 1
track_recoils = false
seed = {SEED}
[material_parameters]
energy_unit = "EV"
mass_unit = "AMU"
Eb = [0.0]
Es = [{SI["Es"]}]
Ec = [{SI["Ec"]}]
Z = [{SI["Z"]}]
m = [{SI["m"]}]
[particle_parameters]
length_unit = "ANGSTROM"
energy_unit = "EV"
mass_unit = "AMU"
N = [{N}]
m = [{m1}]
Z = [{z1}]
E = [{e}]
Ec = [1.0]
Es = [0.0]
pos = [[0.0, 0.0, 0.0]]
dir = [[{DIR[0]}, {DIR[1]}, 0.0]]
[geometry_input]
length_unit = "ANGSTROM"
electronic_stopping_correction_factor = {ck}
densities = [{SI["n"]}]
'''


def main(binary):
    binary = os.path.abspath(binary)
    rows = []
    runs = [("as_si_100k", 33, 74.921595, 1e5, 1.0), ("b_si_100k", 5, 10.811, 1e5, 1.0),
            ("b_si_100k_ck1.5", 5, 10.811, 1e5, 1.5), ("b_si_30k", 5, 10.811, 3e4, 1.0)]
    with tempfile.TemporaryDirectory() as d:
        for cid, z1, m1, e, ck in runs:
            Path(d, cid + ".toml").write_text(toml(cid, z1, m1, e, ck))
            subprocess.run(["nice", binary, "0D", cid + ".toml"], cwd=d, capture_output=True, check=True)
            dep = [list(map(float, l.split(",")[2:5])) for l in open(Path(d, cid + "_deposited.output")) if l.strip()]
            x = [r[0] for r in dep]
            y = [r[1] for r in dep]
            m, s = st.mean(x), st.pstdev(x)
            sk = sum((v - m) ** 3 for v in x) / len(x) / s**3
            row = {"id": cid, "ion": {"Z": z1, "m": m1}, "E": e, "ck": ck, "N": N, "seed": SEED,
                   "angle": math.degrees(math.atan2(DIR[1], DIR[0])),
                   "Rp_A": m, "dRp_A": s, "skew": sk, "lat_A": st.pstdev(y), "n_stopped": len(x)}
            rows.append(row)
            print(f"{cid:16s} Rp={m:.1f} A dRp={s:.1f} A skew={sk:+.3f} lat={row['lat_A']:.1f} A n={len(x)}")
    OUT.write_text(json.dumps({"target": SI, "seeding": "same", "start": "differs", "cases": rows}, indent=1) + "\n")


if __name__ == "__main__":
    main(sys.argv[1])
