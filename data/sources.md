# ions: data sources

Keys used in `elements.csv` (`src_*` columns). Every value in the table comes from one of these.

- `iupac2005`: standard atomic weights as in force in 2005-2006: M. E. Wieser, "Atomic weights of
  the elements 2005", Pure Appl. Chem. 78, 2051 (2006), doi:10.1351/pac200678112051. Values
  checked against the CIAAW list of historical standard atomic weights
  (https://www.ciaaw.org/historical-atomic-weights.htm, data file `IUPAC-TSAW.csv`, retrieved
  2026-11-21). The 2005 table is used rather than the current one because the reference cases
  (RustBCA's README pin: Ar 39.948, W 183.84; Si 28.0855) use its values; later tables give
  intervals for H, B, C, N, O, Si and Ar.
- `pubchem`: densities, g/cm^3, from the PubChem Periodic Table (National Center for
  Biotechnology Information), `https://pubchem.ncbi.nlm.nih.gov/rest/pug/periodictable/JSON`,
  retrieved 2026-11-21. Number densities n = rho N_A / m, checked by `reference/elements.py`.
- `yt96`: Y. Yamamura and H. Tawara, "Energy dependence of ion-induced sputtering yields from
  monatomic solids at normal incidence", NIFS-DATA-23, National Institute for Fusion Science
  (1995), Table 1 (p. 14): surface binding energy Us (the heat of sublimation) and the fitted Q,
  W and s. Published as At. Data Nucl. Data Tables 62, 149 (1996). The report is free at
  https://www.nifs.ac.jp/report/nifs-data023.html. Us is also used as the RustBCA surface binding
  energy Es, except for W and Si.
- `rustbca-w`: W surface binding energy 8.79 eV as in upstream RustBCA's
  `examples/tungsten_tiles_trimesh.toml` (commit 51bee889). Table 1 of `yt96` gives Us = 8.9 eV,
  which is what the Yamamura-Tawara curve uses, and what RustBCA's `scripts/materials.py` and
  README pin use.
- `rustbca-mat`: upstream RustBCA `scripts/materials.py` (commit 51bee889, GPL-3.0): Si Es 4.72 eV
  and the cutoff energies Ec it lists.
- `builder`: Ec = 3.0 eV for metals that `scripts/materials.py` gives no Ec for, following the
  value it uses for most metals. Ec is a simulation cutoff (atoms slower than this are counted as
  stopped), not a material property; at the energies here it barely changes yields.

## Differences from upstream `scripts/materials.py`

| | materials.py | here | why |
|---|---|---|---|
| W Es | 8.9 | 8.79 | the spec's W row; the README-pin test overrides Es to 8.9 |
| W s | 2.8 | 2.8 | same; the spec's spike script used 2.5, Table 1 says 2.8 |
| Si n | 4.9e28 m^-3 | 4.994e28 | rho 2.3296 g/cm^3 |
| Si Us (Y&T only) | 4.72 | 4.63 | Table 1 of `yt96`; Es for RustBCA stays 4.72 |
| Be Q | 2.17 | 1.66 | Table 1 of `yt96` |
| Ti Es | 4.84 | 4.85 | Table 1 of `yt96` |
| Cu Es, Q, W | 4.51, 1.3, 2.14 | 3.49, 1.0, 0.73 | Table 1 of `yt96` |
| Ni Es, Q | 5.42, 1.06 | 4.44, 0.94 | Table 1 of `yt96` |
| Au Q | 1.04 | 1.08 | Table 1 of `yt96` |
| Mo m | 95.95 | 95.94 | IUPAC 2005 |

## The Yamamura-Tawara formula

Implemented from eqs. 15-22 of NIFS-DATA-23. Eq. 17 as printed gives the alpha* branch
0.249 (M2/M1)^0.56 + 0.0035 (M2/M1)^1.5 for M1 >= M2, but the report's worked example on p. 12
(He on Au, M2/M1 = 48.75, alpha* = 3.37, Y = 0.140) and its Fig. 1 use it for M2/M1 > 1, i.e.
M1 <= M2. The code follows the worked example, and a test reproduces its 0.140. The M1 > M2 branch
uses the printed 0.088 (often quoted elsewhere as 0.0875).

For W, Table 1 gives Us = 8.9 eV, Q = 0.72, W = 2.14, s = 2.8. With these, Ar on W gives 0.268,
0.445 and 0.760 atoms/ion at 300 eV, 500 eV and 1 keV (`reference/yamamura_ref.py`).

## Experimental points: none shown (unchecked, not shown)

No experimental point is plotted, because none could be checked against its printed source here:

- G. K. Wehner / N. Laegreid, J. Appl. Phys. 32, 365 (1961), Ar on W at 300 and 500 eV (about
  0.40 and 0.57 as quoted in the brief): paywalled; not checked.
- R. Behrisch and W. Eckstein (eds.), *Sputtering by Particle Bombardment*, Springer (2007),
  Ar on W at 1 keV (about 1 as quoted): not available here; not checked.
- W. Eckstein, IPP 9/132 (2002), He on W: mostly calculated values; not checked.
- NIFS-DATA-23 plots the experimental data it fitted for each pair (Ar on W and He on W among
  them), but as graphs; values read off a log-log graph are not printed values, so they are not
  used. The page links the report instead.

To add a point, put it in `experiment.json` with `ion`, `target`, `E_eV`, `angle`, `Y`, `ref`,
`locator` (table, figure or page), `checked_by` and `checked_on`; the test
`every_point_has_locator` refuses entries without them.

## B in Si: the stopping gate (failed)

Rule (spec): B ships as a preset with a scaled electronic stopping ck only if measured S_e(B in
Si) over 10-200 keV is a constant multiple of RustBCA's Lindhard-Scharff stopping to within
+-10%. `reference/stopping_check.py` compares the measured data sets in the IAEA Electronic
Stopping Power Database (version 2026-09, https://nds.iaea.org/stopping; C. C. Montanari et al.,
Nucl. Instrum. Methods B 551, 165336 (2024)); its SRIM2013 rows are a calculation and are left out.

| Data set | Energies | measured / LS |
|---|---|---|
| Grahmann & Kalbitzer, NIM 132, 119 (1976) | 21-55 keV | 0.98-1.10 |
| Hofker et al., Rad. Effects 24, 223 (1975) | 30-200 keV | 1.44-1.55 |
| Hoffmann et al., Rad. Effects 31, 57 (1976) | 44 keV | 1.40 |
| Siketic et al., NIM B 268, 1768 (2010) | 72-167 keV | 1.36-1.50 |

Over the 12 points the ratio runs from 0.98 to 1.55: the best single constant (1.20) misses by
+-23%. The gate fails, mainly because the measurements disagree with each other (Grahmann &
Kalbitzer sit near LS, the others near 1.5). The IAEA site's terms of use could not be read from
here (the page sits behind a browser check), so no number derived from the database is shipped
either way; the database is cited, not copied.

Consequence: no B preset. B can still be run into Si from the selectors with ck = 1; the page then
notes that light ions in Si overshoot measured ranges with this stopping model. Upstream's CLI,
5,000 ions (`src/fixtures/implant.json`):

| | Rp | dRp | skewness |
|---|---|---|---|
| B in Si, 100 keV, ck 1 | 396 nm | 105 nm | -0.74 |
| B in Si, 100 keV, ck 1.5 | 309 nm | 73 nm | -0.89 |
| B in Si, 30 keV, ck 1 | 127 nm | 49 nm | -0.17 |

For comparison, the usual range tables give Rp about 0.30 um at 100 keV (SRIM; Gibbons) and
about 0.099 um at 30 keV (Gibbons), as quoted in the spec; not checked here against the printed
tables.
