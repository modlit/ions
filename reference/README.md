# ions reference scripts

The fixtures in `../src/fixtures/` come from upstream RustBCA, built at the commit the app pins
(`51bee889956147e3287491d0c68957967235a33c`, RustBCA 3.0.0).

## Build upstream once (scratch, outside the repository)

```
S=.
git clone https://github.com/lcpp-org/RustBCA $S/rustbca
git -C $S/rustbca checkout 51bee889956147e3287491d0c68957967235a33c
# the command-line program
cd $S/rustbca && CARGO_TARGET_DIR=$S/target nice cargo build --release -j 4
# the Python module libRustBCA
uv venv -p 3.13 $S/.venv
uv pip install --python $S/.venv/bin/python setuptools-rust numpy toml
CARGO_BUILD_JOBS=4 nice uv pip install --python $S/.venv/bin/python --no-build-isolation $S/rustbca
```

## Scripts

| Script | What it does |
| --- | --- |
| `ref.py` | `sputtering_yield` / `reflection_coefficient` from the Python module, one subprocess per seed (`RAYON_NUM_THREADS=1`, `LIBRUSTBCA_SEED`), writes `upstream.json` |
| `implant_ref.py <RustBCA binary>` | As and B into Si at 100 keV (and B at 30 keV, and B with ck 1.5) with the command-line program in 0D, writes `implant.json` |
| `usefulness.py` | the usefulness sweeps (angle, energy, implant shape), through `cargo run --release --example sweep` |
| `stopping_check.py` | the B in Si electronic-stopping gate |
| `test_wasm.mjs` | the built `public/ions/ions.wasm` under node: import list, README pin, every `upstream.json` case, timing |
| `page_check.py` | the page in headless Chromium at widths 1400 and 390 |
| `elements.py` | checks `../data/elements.csv` and writes `public/ions/elements.json` |

Run Python with `nice uv run --python $S/.venv/bin/python <script>` from the repository root
(page_check: `nice uv run --with playwright python reference/page_check.py`).
