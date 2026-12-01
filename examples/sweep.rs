// SPDX-License-Identifier: GPL-3.0-or-later
//! One run per line of stdin, one JSON result per line of stdout. Each input line is
//! `z1 m1 z2 m2 n_m3 es ec ck energy_ev angle_deg n seed [recoils]`. With recoils 0 the sputtering
//! pass (which follows every recoil, slow at implant energies) is skipped. Used by
//! reference/usefulness.py.
//! Output: Y, SE(Y), R_N, SE(R_N), R_E and the implant moments (angstroms), plus a 60-bin depth
//! histogram from 0 to `hmax` (4 x Rp, or 1 if nothing stopped).

use ions::engine::*;
use ions::stats::*;
use std::io::BufRead;

fn main() {
    for line in std::io::stdin().lock().lines() {
        let line = line.unwrap();
        let v: Vec<f64> = line.split_whitespace().map(|s| s.parse().unwrap()).collect();
        if v.len() != 12 && v.len() != 13 {
            continue;
        }
        let ion = Ion { z: v[0], m: v[1] };
        let t = Target { z: v[2], m: v[3], n_m3: v[4], es: v[5], ec: v[6], ck: v[7] };
        let beam = Beam { energy_ev: v[8], angle_deg: v[9], seed: v[11] as u64 };
        let n = v[10] as u64;
        let mut s = Run::new(ion, t, beam, Pass::Sputter, n, 0);
        let mut r = Run::new(ion, t, beam, Pass::Reflect, n, 0);
        if v.len() == 12 || v[12] != 0.0 {
            s.step(n);
        }
        r.step(n);
        let sm = summary(s.tally(), r.tally(), beam.energy_ev);
        let m = moments(&r.tally().stopped);
        let (rp, drp, skew, lat) = m.map_or((f64::NAN, f64::NAN, f64::NAN, f64::NAN), |m| (m.rp, m.drp, m.skew, m.lat_y));
        let hmax = if rp.is_finite() { 4.0 * rp } else { 1.0 };
        let mut hist = [0u32; 60];
        for p in &r.tally().stopped {
            let b = (p[0] as f64 / hmax * 60.0).floor();
            if (0.0..60.0).contains(&b) {
                hist[b as usize] += 1;
            }
        }
        let f = |x: f64| if x.is_finite() { format!("{x}") } else { "null".into() };
        println!(
            "{{\"E\":{},\"angle\":{},\"N\":{n},\"Y\":{},\"Y_se\":{},\"R_N\":{},\"R_N_se\":{},\"R_E\":{},\"n_stopped\":{},\"Rp\":{},\"dRp\":{},\"skew\":{},\"lat\":{},\"hmax\":{hmax},\"hist\":{:?}}}",
            v[8], v[9], sm.y, sm.y_se, sm.r_n, sm.r_n_se, sm.r_e, r.tally().stopped.len(), f(rp), f(drp), f(skew), f(lat), hist
        );
    }
}
