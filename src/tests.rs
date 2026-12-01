// SPDX-License-Identifier: GPL-3.0-or-later
use crate::engine::*;

const AR: Ion = Ion { z: 18.0, m: 39.948 };
const W_PIN: Target = Target { z: 74.0, m: 183.84, n_m3: 6.306e28, es: 8.9, ec: 3.0, ck: 1.0 };

#[test]
fn readme_pin_bit_for_bit() {
    let beam = Beam { energy_ev: 1000.0, angle_deg: 0.0, seed: 0 };
    let mut s = Run::new(AR, W_PIN, beam, Pass::Sputter, 10_000, 0);
    assert_eq!(s.step(10_000), 10_000);
    assert_eq!(s.tally().sputtered, 10291);
    let mut r = Run::new(AR, W_PIN, beam, Pass::Reflect, 10_000, 0);
    r.step(10_000);
    assert_eq!(r.tally().reflected, 3297);
    let re = r.tally().reflected_energy / 1000.0 / 1e4; // (sum/EV)/E0/N, as upstream
    assert!(((re - 0.09767736052353852) / 0.09767736052353852).abs() < 1e-15, "R_E {re}");
}

use crate::stats::*;
use serde_json::Value;

const W: Target = Target { z: 74.0, m: 183.84, n_m3: 6.306e28, es: 8.79, ec: 3.0, ck: 1.0 };
const SI: Target = Target { z: 14.0, m: 28.0855, n_m3: 4.994e28, es: 4.72, ec: 1.5, ck: 1.0 };
const AS: Ion = Ion { z: 33.0, m: 74.921595 };

fn both(ion: Ion, t: Target, beam: Beam, n: u64, chunk: u64, n_traj: usize) -> (Run, Run) {
    let mut s = Run::new(ion, t, beam, Pass::Sputter, n, n_traj);
    let mut r = Run::new(ion, t, beam, Pass::Reflect, n, 0);
    while s.step(chunk) < n {}
    while r.step(chunk) < n {}
    (s, r)
}

fn fixture(name: &str) -> Value {
    let p = format!("{}/src/fixtures/{name}", env!("CARGO_MANIFEST_DIR"));
    serde_json::from_str(&std::fs::read_to_string(p).unwrap()).unwrap()
}

#[test]
fn fixtures_bit_for_bit() {
    let f = fixture("upstream.json");
    for c in f["cases"].as_array().unwrap() {
        let g = |v: &Value, k: &str| v[k].as_f64().unwrap();
        let ion = Ion { z: g(&c["ion"], "Z"), m: g(&c["ion"], "m") };
        let tt = &c["target"];
        let t = Target { z: g(tt, "Z"), m: g(tt, "m"), n_m3: g(tt, "n_m3"), es: g(tt, "Es"), ec: g(tt, "Ec"), ck: 1.0 };
        let n = c["N"].as_u64().unwrap();
        let beam = Beam { energy_ev: g(c, "E"), angle_deg: g(c, "angle"), seed: c["seed"].as_u64().unwrap() };
        let (s, r) = both(ion, t, beam, n, 250, 0);
        let id = c["id"].as_str().unwrap();
        assert_eq!(s.tally().sputtered, (g(c, "Y") * n as f64).round() as u64, "{id} sputtered");
        assert_eq!(r.tally().reflected, (g(c, "R_N") * n as f64).round() as u64, "{id} reflected");
        let sm = summary(s.tally(), r.tally(), beam.energy_ev);
        assert!((sm.r_e - g(c, "R_E")).abs() < 1e-12, "{id} R_E {} vs {}", sm.r_e, g(c, "R_E"));
    }
}

#[test]
fn chunking_does_not_change_results() {
    let beam = Beam { energy_ev: 1000.0, angle_deg: 0.0, seed: 3 };
    let (s0, r0) = both(AR, W, beam, 2000, 2000, 0);
    for chunk in [250, 7, 1000] {
        let (s, r) = both(AR, W, beam, 2000, chunk, 0);
        assert_eq!(s.tally().sputtered, s0.tally().sputtered);
        assert_eq!(s.tally().sputtered_sq, s0.tally().sputtered_sq);
        assert_eq!(r.tally().reflected, r0.tally().reflected);
        assert_eq!(r.tally().reflected_energy.to_bits(), r0.tally().reflected_energy.to_bits());
        assert_eq!(r.tally().stopped, r0.tally().stopped);
    }
}

#[test]
fn tracking_does_not_change_results() {
    let beam = Beam { energy_ev: 1000.0, angle_deg: 0.0, seed: 0 };
    let mut a = Run::new(AR, W, beam, Pass::Sputter, 500, 30);
    let mut b = Run::new(AR, W, beam, Pass::Sputter, 500, 0);
    a.step(500);
    b.step(500);
    assert_eq!(a.tally().sputtered, b.tally().sputtered);
    assert_eq!(a.tally().sputtered_sq, b.tally().sputtered_sq);
    assert!(b.tally().tracks.is_empty());
    let tr = &a.tally().tracks;
    assert!(tr.iter().all(|t| t.ion < 30));
    let start = a.start_a();
    let inc: Vec<_> = tr.iter().filter(|t| t.incident).collect();
    assert_eq!(inc.len(), 30);
    for t in &inc {
        let p = t.pts[0];
        assert!((p[0] - start[0]).abs() < 1.0 && p[1].abs() < 1.0 && p[2].abs() < 1.0, "start {p:?}");
        assert!(t.pts.len() >= 2);
    }
    assert!(tr.iter().any(|t| !t.incident && t.left), "some sputtered recoil tracks");
    // In pass R, a stopped incident ion's track ends where it stopped.
    let mut r = Run::new(AR, W, beam, Pass::Reflect, 30, 30);
    let mut r0 = Run::new(AR, W, beam, Pass::Reflect, 30, 0);
    r.step(30);
    r0.step(30);
    assert_eq!(r.tally().reflected, r0.tally().reflected);
    let ends: Vec<[f32; 3]> = r.tally().tracks.iter().filter(|t| t.incident && !t.left).map(|t| *t.pts.last().unwrap()).collect();
    assert_eq!(ends.len(), r.tally().stopped.len());
    for (e, s) in ends.iter().zip(&r.tally().stopped) {
        for k in 0..3 {
            assert!((e[k] - s[k]).abs() < 1e-3, "end {e:?} stopped {s:?}");
        }
    }
}

#[test]
fn se_matches_seed_spread() {
    let mut ys = vec![];
    let mut ses = vec![];
    for seed in 0..5 {
        let beam = Beam { energy_ev: 500.0, angle_deg: 0.0, seed };
        let (s, r) = both(AR, W, beam, 2000, 2000, 0);
        let sm = summary(s.tally(), r.tally(), 500.0);
        ys.push(sm.y);
        ses.push(sm.y_se);
    }
    let m = ys.iter().sum::<f64>() / 5.0;
    let sd = (ys.iter().map(|y| (y - m).powi(2)).sum::<f64>() / 4.0).sqrt();
    let se = ses.iter().sum::<f64>() / 5.0;
    assert!(se / sd < 1.6 && sd / se < 1.6, "mean SE {se} vs seed sd {sd}");
}

#[test]
fn moments_known_data() {
    let pts: Vec<[f32; 3]> = vec![[1.0, 1.0, 0.0], [2.0, -1.0, 0.0], [3.0, 1.0, 0.0], [10.0, -1.0, 0.0]];
    let m = moments(&pts).unwrap();
    // mean 4; deviations -3,-2,-1,6; var (9+4+1+36)/4 = 12.5; third moment (-27-8-1+216)/4 = 45
    assert_eq!(m.n_stopped, 4);
    assert!((m.rp - 4.0).abs() < 1e-12);
    assert!((m.drp - 12.5f64.sqrt()).abs() < 1e-12);
    assert!((m.skew - 45.0 / 12.5f64.powf(1.5)).abs() < 1e-12);
    assert!((m.lat_y - 1.0).abs() < 1e-12);
    // y sd 1, z sd 0: mean of the two
    assert!((m.lat_yz - 0.5).abs() < 1e-12);
}

#[test]
fn zero_yield_is_clean() {
    let beam = Beam { energy_ev: 20.0, angle_deg: 0.0, seed: 0 };
    let (s, r) = both(AR, W, beam, 2000, 250, 0);
    let sm = summary(s.tally(), r.tally(), 20.0);
    assert_eq!(sm.y, 0.0);
    assert_eq!(sm.y_se, 0.0);
    for v in [sm.y, sm.y_se, sm.r_n, sm.r_n_se, sm.r_e] {
        assert!(v.is_finite());
    }
}

#[test]
fn all_reflected_moments() {
    assert!(moments(&[]).is_none());
    assert!(moments(&[[1.0, 0.0, 0.0]]).is_none());
    let sm = summary(&Tally::default(), &Tally::default(), 100.0);
    assert!(sm.y.is_finite() && sm.r_n.is_finite() && sm.r_e.is_finite());
}

#[test]
fn implant_as_si() {
    let f = fixture("implant.json");
    let c = f["cases"].as_array().unwrap().iter().find(|c| c["id"] == "as_si_100k").unwrap();
    let beam = Beam { energy_ev: 1e5, angle_deg: c["angle"].as_f64().unwrap(), seed: 1 };
    let mut r = Run::new(AS, SI, beam, Pass::Reflect, 5000, 0);
    r.step(5000);
    let m = moments(&r.tally().stopped).unwrap();
    let rp = c["Rp_A"].as_f64().unwrap();
    let drp = c["dRp_A"].as_f64().unwrap();
    assert!((m.rp / rp - 1.0).abs() < 0.02, "Rp {} vs {rp}", m.rp);
    assert!((m.drp / drp - 1.0).abs() < 0.05, "dRp {} vs {drp}", m.drp);
    assert!(m.rp > 600.0 && m.rp < 750.0);
}

#[test]
fn native_is_fast() {
    let t = std::time::Instant::now();
    let beam = Beam { energy_ev: 1000.0, angle_deg: 0.0, seed: 0 };
    both(AR, W, beam, 5000, 250, 30);
    let s = t.elapsed().as_secs_f64();
    eprintln!("Ar on W 1 keV, 5k ions, both passes: {s:.2} s");
    assert!(s < 3.0);
}

use crate::yamamura::*;

#[test]
fn yamamura_1982_matches_upstream() {
    let f = fixture("yamamura.json");
    let want = [0.209, 0.338, 0.560];
    for (c, w) in f["yamamura_1982"].as_array().unwrap().iter().zip(want) {
        let e = c["E"].as_f64().unwrap();
        let y = yamamura_1982(18.0, 39.948, 74.0, 183.84, 8.9, 0.72, e);
        assert!((y - c["Y"].as_f64().unwrap()).abs() < 1e-9, "{e}: {y}");
        assert!((y - w).abs() < 1e-3, "{e}: {y} vs {w}");
    }
}

#[test]
fn yamamura_tawara_matches_reference() {
    let f = fixture("yamamura.json");
    let t = &f["target"];
    let g = |v: &Value, k: &str| v[k].as_f64().unwrap();
    for c in f["yamamura_tawara"].as_array().unwrap() {
        let (z1, m1) = if c["ion"] == "Ar" { (18.0, 39.948) } else { (2.0, 4.002602) };
        let y = yamamura_tawara(z1, m1, g(t, "Z"), g(t, "m"), g(t, "Us"), g(t, "Q"), g(t, "W"), g(t, "s"), g(c, "E"));
        assert!((y - g(c, "Y")).abs() < 1e-9, "{c}: {y}");
        let th = threshold_tawara(m1, g(t, "m"), g(t, "Us"));
        assert!((th - g(c, "Eth")).abs() < 1e-9);
    }
    // The report's worked example: He on Au, 1 keV -> 0.140.
    let x = &f["worked_example"];
    let y = yamamura_tawara(g(x, "z1"), g(x, "m1"), g(x, "z2"), g(x, "m2"), g(x, "us"), g(x, "q"), g(x, "w"), g(x, "s"), g(x, "E"));
    assert!((y - 0.140).abs() < 0.001, "worked example {y}");
}

#[test]
fn below_threshold_is_zero() {
    let th = threshold_tawara(39.948, 183.84, 8.9);
    assert!(th > 20.0 && th < 100.0, "{th}");
    assert_eq!(yamamura_tawara(18.0, 39.948, 74.0, 183.84, 8.9, 0.72, 2.14, 2.8, th * 0.99), 0.0);
    assert_eq!(yamamura_tawara(18.0, 39.948, 74.0, 183.84, 8.9, 0.72, 2.14, 2.8, th), 0.0);
    assert!(yamamura_tawara(18.0, 39.948, 74.0, 183.84, 8.9, 0.72, 2.14, 2.8, th * 1.5) > 0.0);
    assert_eq!(yamamura_1982(18.0, 39.948, 74.0, 183.84, 8.9, 0.72, 10.0), 0.0);
}

fn csv_rows(path: &str) -> Vec<std::collections::HashMap<String, String>> {
    let text = std::fs::read_to_string(format!("{}/{path}", env!("CARGO_MANIFEST_DIR"))).unwrap();
    let mut lines = text.lines();
    let head: Vec<String> = lines.next().unwrap().split(',').map(String::from).collect();
    lines.filter(|l| !l.is_empty()).map(|l| head.iter().cloned().zip(l.split(',').map(String::from)).collect()).collect()
}

#[test]
fn table_is_complete() {
    let rows = csv_rows("data/elements.csv");
    assert!((20..=30).contains(&rows.len()), "{} rows", rows.len());
    let sources = std::fs::read_to_string(format!("{}/data/sources.md", env!("CARGO_MANIFEST_DIR"))).unwrap();
    for need in ["H", "He", "B", "C", "N", "O", "Ne", "Si", "P", "Ar", "As", "Kr", "Xe", "Ga", "Ti", "Fe", "Ni", "Cu", "Mo", "Ag", "Ta", "W", "Au"] {
        assert!(rows.iter().any(|r| r["symbol"] == need), "missing {need}");
    }
    for r in &rows {
        for k in ["src_m", "src_rho", "src_Es", "src_Ec", "src_Q"] {
            let key = &r[k];
            if !key.is_empty() {
                assert!(sources.contains(&format!("`{key}`")), "{} {k}: no source `{key}` in sources.md", r["symbol"]);
            }
        }
        if r["target_ok"] == "1" {
            for k in ["n_A3", "Es_eV", "Ec_eV", "rho_gcc"] {
                assert!(r[k].parse::<f64>().unwrap() > 0.0, "{} {k}", r["symbol"]);
            }
            for k in ["src_m", "src_rho", "src_Es", "src_Ec"] {
                assert!(!r[k].is_empty(), "{} {k}", r["symbol"]);
            }
            if !r["Q"].is_empty() {
                assert!(!r["src_Q"].is_empty() && !r["Us_eV"].is_empty() && !r["W"].is_empty() && !r["s"].is_empty());
            }
        }
    }
    let row = |s: &str| rows.iter().find(|r| r["symbol"] == s).unwrap();
    let w = row("W");
    assert_eq!([&w["Z"], &w["m_amu"], &w["n_A3"], &w["Es_eV"], &w["Ec_eV"]], ["74", "183.84", "0.06306", "8.79", "3.0"]);
    let si = row("Si");
    assert_eq!([&si["Z"], &si["m_amu"], &si["n_A3"], &si["Es_eV"], &si["Ec_eV"]], ["14", "28.0855", "0.04994", "4.72", "1.5"]);
    for g in ["H", "He", "N", "O", "Ne", "Ar", "Kr", "Xe"] {
        assert_eq!(row(g)["target_ok"], "0", "{g} is a gas");
    }
}

#[test]
fn every_point_has_locator() {
    let f = fixture("../../data/experiment.json");
    for p in f.as_array().unwrap() {
        for k in ["locator", "checked_by", "checked_on", "ref"] {
            assert!(p[k].as_str().is_some_and(|s| !s.is_empty()), "{p}: {k}");
        }
    }
}

#[test]
fn exports_round_trip() {
    use crate::exports::*;
    set_ion(18.0, 39.948);
    set_target(74.0, 183.84, 0.06306, 8.9, 3.0, 1.0);
    assert_eq!(set_beam(5.0, 0.0, 0), 1);
    assert_eq!(set_beam(18.0 * 39.948 * 25e3, 0.0, 0), 1);
    assert_eq!(set_beam(1000.0, 90.0, 0), 2);
    assert_eq!(set_beam(1000.0, 0.0, 0), 0);
    begin(0, 10_000, 30);
    while step(250) < 10_000 {}
    begin(1, 10_000, 0);
    while step(250) < 10_000 {}
    let s = unsafe { std::slice::from_raw_parts(summary_ptr(), SUMMARY_LEN) };
    assert_eq!(s[0], 10_000.0);
    assert_eq!(s[1], 10291.0);
    assert_eq!(s[3], 10_000.0);
    assert_eq!(s[4], 3297.0);
    assert_eq!(s[6], 1.0291);
    assert!((s[10] - 0.09767736052353852).abs() < 1e-15);
    let m = unsafe { std::slice::from_raw_parts(moments_ptr(), 6) };
    assert_eq!(m[0] as usize * 3, stopped_len() as usize);
    assert!(m[1] > 0.0 && m[1].is_finite());
    let tl = tracks_len() as usize;
    let t = unsafe { std::slice::from_raw_parts(tracks_ptr(), tl) };
    // [ion, incident, left, npts, x0, y0, ...] per track
    let (mut i, mut n_inc) = (0, 0);
    while i < t.len() {
        assert!(t[i] < 30.0);
        n_inc += t[i + 1] as usize;
        i += 4 + 2 * t[i + 3] as usize;
    }
    assert_eq!(i, t.len());
    assert_eq!(n_inc, 30);
    // Without the sputtering pass, the tracks are the ion paths of the reflection pass.
    skip_sputter();
    begin(1, 50, 30);
    step(50);
    let tl = tracks_len() as usize;
    let t = unsafe { std::slice::from_raw_parts(tracks_ptr(), tl) };
    let (mut i, mut n) = (0, 0);
    while i < t.len() {
        assert_eq!(t[i + 1], 1.0, "only incident ions");
        n += 1;
        i += 4 + 2 * t[i + 3] as usize;
    }
    assert_eq!(n, 30);
    // Nothing stopped: moments NaN, not a crash.
    set_beam(1000.0, 89.0, 0);
    begin(1, 0, 0);
    let m = unsafe { std::slice::from_raw_parts(moments_ptr(), 6) };
    assert_eq!(m[0], 0.0);
    assert!(m[1].is_nan());
}
