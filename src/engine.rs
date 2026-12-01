// SPDX-License-Identifier: GPL-3.0-or-later
//! A serial driver for upstream RustBCA's `single_ion_bca` on a 0D (homogeneous, semi-infinite)
//! elemental target, seeded as upstream's Python `sputtering_yield` / `reflection_coefficient`
//! are: one ChaCha8 RNG seeded once, then `set_stream(ion index)` before every ion. Because
//! `set_stream` also rewinds the block position, ion i's history depends only on (seed, i), so
//! results are identical to upstream's and independent of how the run is split into steps.

use libRustBCA::{bca, consts::EV, enums::*, geometry, input::Options, material, particle};
use rand::{SeedableRng, rngs::ChaCha8Rng};
use std::f64::consts::PI;

#[derive(Clone, Copy, Debug)]
pub struct Ion {
    pub z: f64,
    pub m: f64,
}

/// An elemental target. `n_m3` is the number density in m^-3; `es` the surface binding energy
/// and `ec` the cutoff energy, both eV; `ck` the electronic stopping correction factor.
#[derive(Clone, Copy, Debug)]
pub struct Target {
    pub z: f64,
    pub m: f64,
    pub n_m3: f64,
    pub es: f64,
    pub ec: f64,
    pub ck: f64,
}

#[derive(Clone, Copy, Debug)]
pub struct Beam {
    pub energy_ev: f64,
    /// From the surface normal, degrees.
    pub angle_deg: f64,
    pub seed: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pass {
    /// Recoils followed: sputtered atoms and the cascade.
    Sputter,
    /// Recoils not followed: reflection and where incident ions stop.
    Reflect,
}

/// One ion or recoil path, positions in angstroms (x depth, y and z lateral).
#[derive(Clone, Debug, Default)]
pub struct Track {
    pub ion: u32,
    pub incident: bool,
    pub left: bool,
    pub pts: Vec<[f32; 3]>,
}

#[derive(Clone, Debug, Default)]
pub struct Tally {
    pub n: u64,
    pub sputtered: u64,
    /// Sum over ions of (atoms sputtered by that ion)^2, for the standard error of Y.
    pub sputtered_sq: u64,
    pub reflected: u64,
    /// Total energy of reflected ions, eV, summed as upstream does (Moller-Knuth TwoSum).
    pub reflected_energy: f64,
    /// Where incident ions stopped (pass R only), angstroms.
    pub stopped: Vec<[f32; 3]>,
    pub tracks: Vec<Track>,
    e_sum: f64,
    e_res: f64,
}

pub struct Run {
    material: material::Material<geometry::Mesh0D>,
    options: Options,
    options_track: Options,
    ion: Ion,
    beam: Beam,
    pass: Pass,
    rng: ChaCha8Rng,
    x0: f64,
    ux: f64,
    uy: f64,
    n_total: u64,
    n_traj: usize,
    tally: Tally,
}

/// Upstream's deterministic sum (lib.rs, python feature only, so copied here).
fn two_sum(a: f64, b: f64) -> (f64, f64) {
    let s = a + b;
    let b_prime = s - a;
    let a_prime = s - b_prime;
    (s, (a - a_prime) + (b - b_prime))
}

const ANGSTROM: f64 = 1e-10;

fn to_a(v: f64) -> f32 {
    (v / ANGSTROM) as f32
}

impl Run {
    pub fn new(ion: Ion, target: Target, beam: Beam, pass: Pass, n_total: u64, n_traj: usize) -> Run {
        let recoils = pass == Pass::Sputter;
        let options = Options::default_options(recoils);
        let mut options_track = Options::default_options(recoils);
        options_track.track_recoil_trajectories = true;
        let mp = material::MaterialParameters {
            energy_unit: "EV".to_string(),
            mass_unit: "AMU".to_string(),
            Eb: vec![0.0],
            Es: vec![target.es],
            Ec: vec![target.ec],
            Ed: vec![0.0],
            Z: vec![target.z],
            m: vec![target.m],
            interaction_index: vec![0],
            surface_binding_model: SurfaceBindingModel::AVERAGE,
            bulk_binding_model: BulkBindingModel::INDIVIDUAL,
        };
        let gi = geometry::Mesh0DInput {
            length_unit: "M".to_string(),
            densities: vec![target.n_m3],
            electronic_stopping_correction_factor: target.ck,
        };
        let material = material::Material::<geometry::Mesh0D>::new(&mp, &gi);
        let x0 = -material.geometry.energy_barrier_thickness;
        let a = beam.angle_deg / 180.0 * PI;
        Run {
            material,
            options,
            options_track,
            ion,
            beam,
            pass,
            rng: ChaCha8Rng::seed_from_u64(beam.seed),
            x0,
            ux: a.cos(),
            uy: a.sin(),
            n_total,
            n_traj,
            tally: Tally::default(),
        }
    }

    /// Start position of every ion, angstroms.
    pub fn start_a(&self) -> [f32; 3] {
        [to_a(self.x0), 0.0, 0.0]
    }

    pub fn done(&self) -> u64 {
        self.tally.n
    }

    pub fn total(&self) -> u64 {
        self.n_total
    }

    /// Runs up to `n` more ions (never past `n_total`); returns the number done so far.
    pub fn step(&mut self, n: u64) -> u64 {
        let end = (self.tally.n + n).min(self.n_total);
        while self.tally.n < end {
            let index = self.tally.n;
            let track = (index as usize) < self.n_traj;
            let mut p = particle::Particle::default_incident(
                self.ion.m, self.ion.z, self.beam.energy_ev, 1.0, 0.0, self.x0, self.ux, self.uy, 0.0,
            );
            p.track_trajectories = track;
            if track {
                p.update_trajectory_tracker();
            }
            self.rng.set_stream(index);
            let opts = if track { &self.options_track } else { &self.options };
            let out = bca::single_ion_bca(p, &self.material, opts, &mut self.rng);
            let t = &mut self.tally;
            let mut k = 0u64;
            for q in &out {
                let out_going = q.E > 0.0 && q.dir.x < 0.0 && q.left;
                match self.pass {
                    Pass::Sputter => {
                        if out_going && !q.incident {
                            k += 1;
                        }
                    }
                    Pass::Reflect => {
                        if out_going && q.incident {
                            t.reflected += 1;
                            let (s, r) = two_sum(t.e_sum, q.E);
                            t.e_sum = s;
                            t.e_res += r;
                        }
                        if !q.left && q.incident {
                            t.stopped.push([to_a(q.pos.x), to_a(q.pos.y), to_a(q.pos.z)]);
                        }
                    }
                }
                if track {
                    t.tracks.push(Track {
                        ion: index as u32,
                        incident: q.incident,
                        left: q.left,
                        pts: q.trajectory.iter().map(|e| [to_a(e.x), to_a(e.y), to_a(e.z)]).collect(),
                    });
                }
            }
            t.sputtered += k;
            t.sputtered_sq += k * k;
            t.reflected_energy = (t.e_sum + t.e_res) / EV;
            t.n += 1;
        }
        self.tally.n
    }

    pub fn tally(&self) -> &Tally {
        &self.tally
    }
}
