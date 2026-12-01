// SPDX-License-Identifier: GPL-3.0-or-later
//! Plain `extern "C"` exports with static state, for a hand-written web worker.
//!
//! Sequence: `set_ion`, `set_target`, `set_beam` (checks the ranges), then for each pass
//! `begin(pass, n, n_traj)` and `step(chunk)` until it returns n. Pass 0 (sputtering, recoils
//! followed) gives Y and the cascade tracks; pass 1 (reflection, recoils not followed) gives R and
//! where ions stop. Results are read through the `*_ptr` / `*_len` pairs, valid until the next call.

use crate::engine::{Beam, Ion, Pass, Run, Target};
use crate::stats::{moments, summary};
use crate::yamamura;
use std::cell::RefCell;

/// [N_S, sputtered, sputtered_sq, N_R, reflected, reflected_energy_eV, Y, SE(Y), R_N, SE(R_N), R_E]
pub const SUMMARY_LEN: usize = 11;

struct State {
    ion: Ion,
    target: Target,
    beam: Beam,
    sputter: Option<Run>,
    reflect: Option<Run>,
    current: u32,
    summary: [f64; SUMMARY_LEN],
    moments: [f64; 6],
    stopped: Vec<f32>,
    tracks: Vec<f32>,
}

thread_local! {
    static STATE: RefCell<State> = RefCell::new(State {
        ion: Ion { z: 18.0, m: 39.948 },
        target: Target { z: 74.0, m: 183.84, n_m3: 6.306e28, es: 8.79, ec: 3.0, ck: 1.0 },
        beam: Beam { energy_ev: 1000.0, angle_deg: 0.0, seed: 0 },
        sputter: None,
        reflect: None,
        current: 0,
        summary: [0.0; SUMMARY_LEN],
        moments: [0.0; 6],
        stopped: Vec::new(),
        tracks: Vec::new(),
    });
}

fn with<R>(f: impl FnOnce(&mut State) -> R) -> R {
    STATE.with(|s| f(&mut s.borrow_mut()))
}

/// Lowest and highest energies accepted, eV: 10 eV up to 25 keV per amu of ion mass.
pub fn energy_range(m1: f64) -> (f64, f64) {
    (10.0, 25e3 * m1)
}

#[unsafe(no_mangle)]
pub extern "C" fn set_ion(z: f64, m: f64) {
    with(|s| s.ion = Ion { z, m });
}

/// `n_a3` in atoms per cubic angstrom.
#[unsafe(no_mangle)]
pub extern "C" fn set_target(z: f64, m: f64, n_a3: f64, es: f64, ec: f64, ck: f64) {
    with(|s| s.target = Target { z, m, n_m3: n_a3 * 1e30, es, ec, ck });
}

/// 0: accepted; 1: energy out of range; 2: angle out of range (0-89 degrees).
#[unsafe(no_mangle)]
pub extern "C" fn set_beam(e_ev: f64, angle_deg: f64, seed: u32) -> u32 {
    with(|s| {
        let (lo, hi) = energy_range(s.ion.m);
        if !(e_ev >= lo && e_ev <= hi) {
            return 1;
        }
        if !(0.0..=89.0).contains(&angle_deg) {
            return 2;
        }
        s.beam = Beam { energy_ev: e_ev, angle_deg, seed: seed as u64 };
        0
    })
}

/// Starts a pass (0 sputtering, 1 reflection), clearing that pass's earlier results.
#[unsafe(no_mangle)]
pub extern "C" fn begin(pass: u32, n_total: u32, n_traj: u32) {
    with(|s| {
        let p = if pass == 0 { Pass::Sputter } else { Pass::Reflect };
        let run = Run::new(s.ion, s.target, s.beam, p, n_total as u64, n_traj as usize);
        if pass == 0 {
            s.sputter = Some(run);
        } else {
            s.reflect = Some(run);
        }
        s.current = pass;
    });
}

/// Clears the sputtering pass, for runs that skip it.
#[unsafe(no_mangle)]
pub extern "C" fn skip_sputter() {
    with(|s| s.sputter = None);
}

/// Runs up to `n` more ions of the current pass; returns the ions done so far in it.
#[unsafe(no_mangle)]
pub extern "C" fn step(n: u32) -> u32 {
    with(|s| {
        let run = if s.current == 0 { s.sputter.as_mut() } else { s.reflect.as_mut() };
        run.map_or(0, |r| r.step(n as u64) as u32)
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn summary_ptr() -> *const f64 {
    with(|s| {
        let empty = Default::default();
        let ts = s.sputter.as_ref().map_or(&empty, |r| r.tally());
        let tr = s.reflect.as_ref().map_or(&empty, |r| r.tally());
        let sm = summary(ts, tr, s.beam.energy_ev);
        s.summary = [
            ts.n as f64,
            ts.sputtered as f64,
            ts.sputtered_sq as f64,
            tr.n as f64,
            tr.reflected as f64,
            tr.reflected_energy,
            sm.y,
            sm.y_se,
            sm.r_n,
            sm.r_n_se,
            sm.r_e,
        ];
        s.summary.as_ptr()
    })
}

/// [n_stopped, Rp, dRp, skewness, lateral sd of y, mean of y and z sd], angstroms; NaN for the
/// moments when fewer than 2 ions stopped.
#[unsafe(no_mangle)]
pub extern "C" fn moments_ptr() -> *const f64 {
    with(|s| {
        let stopped = s.reflect.as_ref().map_or(&[][..], |r| &r.tally().stopped[..]);
        s.moments = match moments(stopped) {
            Some(m) => [m.n_stopped as f64, m.rp, m.drp, m.skew, m.lat_y, m.lat_yz],
            None => [stopped.len() as f64, f64::NAN, f64::NAN, f64::NAN, f64::NAN, f64::NAN],
        };
        s.moments.as_ptr()
    })
}

/// Stopped positions, xyz angstroms flattened. Call `stopped_len` first: it fills the buffer.
#[unsafe(no_mangle)]
pub extern "C" fn stopped_len() -> u32 {
    with(|s| {
        s.stopped.clear();
        if let Some(r) = &s.reflect {
            s.stopped.extend(r.tally().stopped.iter().flatten());
        }
        s.stopped.len() as u32
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn stopped_ptr() -> *const f32 {
    with(|s| s.stopped.as_ptr())
}

/// Tracks of the first ions of the sputtering pass (or of the reflection pass, ion paths only, when
/// the sputtering pass was skipped), flattened: per track
/// [ion, incident 0/1, left 0/1, npts, x0, y0, x1, y1, ...], angstroms (x depth, y lateral).
/// Call `tracks_len` first: it fills the buffer.
#[unsafe(no_mangle)]
pub extern "C" fn tracks_len() -> u32 {
    with(|s| {
        s.tracks.clear();
        let run = s.sputter.as_ref().or(s.reflect.as_ref());
        if let Some(r) = run {
            for t in &r.tally().tracks {
                s.tracks.extend([t.ion as f32, t.incident as u8 as f32, t.left as u8 as f32, t.pts.len() as f32]);
                for p in &t.pts {
                    s.tracks.extend([p[0], p[1]]);
                }
            }
        }
        s.tracks.len() as u32
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn tracks_ptr() -> *const f32 {
    with(|s| s.tracks.as_ptr())
}

#[unsafe(no_mangle)]
#[allow(clippy::too_many_arguments)]
pub extern "C" fn yamamura_tawara(z1: f64, m1: f64, z2: f64, m2: f64, us: f64, q: f64, w: f64, s: f64, e: f64) -> f64 {
    yamamura::yamamura_tawara(z1, m1, z2, m2, us, q, w, s, e)
}

#[unsafe(no_mangle)]
pub extern "C" fn threshold_tawara(m1: f64, m2: f64, us: f64) -> f64 {
    yamamura::threshold_tawara(m1, m2, us)
}

/// Lowest and highest accepted energy for the current ion: 0 lowest, 1 highest.
#[unsafe(no_mangle)]
pub extern "C" fn energy_limit(which: u32) -> f64 {
    with(|s| {
        let (lo, hi) = energy_range(s.ion.m);
        if which == 0 { lo } else { hi }
    })
}
