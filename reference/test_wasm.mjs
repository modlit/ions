// SPDX-License-Identifier: GPL-3.0-or-later
// Checks public/ions/ions.wasm under node: its import list is the one worker.js expects, the
// README pin and every upstream.json case are bit for bit through 250-ion chunks, the speed, and
// the range checks. Run: node reference/test_wasm.mjs
import { readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { dirname, join } from 'node:path';

const here = dirname(fileURLToPath(import.meta.url));
const root = join(here, '..', '..', '..');
const bytes = readFileSync(join(root, 'public', 'ions', 'ions.wasm'));
const mod = new WebAssembly.Module(bytes);
let fails = 0;
const check = (ok, msg) => { console.log((ok ? 'ok   ' : 'FAIL ') + msg); if (!ok) fails++; };

const got = WebAssembly.Module.imports(mod).map((i) => `${i.module}.${i.name}`);
const workerSrc = readFileSync(join(root, 'public', 'ions', 'worker.js'), 'utf8');
const expected = [...workerSrc.match(/EXPECTED_IMPORTS = \[([\s\S]*?)\];/)[1].matchAll(/'([^']+)'/g)].map((m) => m[1]);
check(JSON.stringify(got) === JSON.stringify(expected), `import list matches worker.js (${got.length} imports)`);

const imports = {};
for (const im of WebAssembly.Module.imports(mod)) {
  imports[im.module] ??= {};
  imports[im.module][im.name] = () => { throw new Error('unexpected import ' + im.module + '.' + im.name); };
}
const w = new WebAssembly.Instance(mod, imports).exports;
const summary = () => Array.from(new Float64Array(w.memory.buffer, w.summary_ptr(), 11));

function both(ion, t, e, angle, n, seed) {
  w.set_ion(ion.Z, ion.m);
  w.set_target(t.Z, t.m, t.n_m3 / 1e30, t.Es, t.Ec, 1.0);
  if (w.set_beam(e, angle, seed) !== 0) throw new Error('beam refused');
  for (const p of [0, 1]) {
    w.begin(p, n, p === 0 ? 30 : 0);
    while (w.step(250) < n);
  }
  return summary();
}

const fx = JSON.parse(readFileSync(join(here, '..', 'src', 'fixtures', 'upstream.json'), 'utf8'));
for (const c of fx.cases) {
  const s = both(c.ion, c.target, c.E, c.angle, c.N, c.seed);
  const ok = s[1] === Math.round(c.Y * c.N) && s[4] === Math.round(c.R_N * c.N) && Math.abs(s[10] - c.R_E) < 1e-12;
  check(ok, `${c.id}: sputtered ${s[1]}, reflected ${s[4]}, R_E ${s[10]}` + (c.id === 'readme_pin' ? ' (README pin)' : ''));
}

const AR = { Z: 18, m: 39.948 };
const W = { Z: 74, m: 183.84, n_m3: 6.306e28, Es: 8.79, Ec: 3.0 };
const t0 = performance.now();
both(AR, W, 1000, 0, 5000, 0);
const ms = performance.now() - t0;
check(ms < 6000, `Ar on W, 1 keV, 5k ions, both passes: ${(ms / 1000).toFixed(2)} s in node (< 6 s)`);

w.set_ion(18, 39.948);
check(w.set_beam(5, 0, 0) === 1, 'set_beam(5 eV) refused with 1');
check(w.set_beam(1000, 90, 0) === 2, 'set_beam(90 deg) refused with 2');

console.log(fails ? `${fails} failed` : 'all passed');
process.exit(fails ? 1 : 0);
