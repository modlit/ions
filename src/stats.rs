// SPDX-License-Identifier: GPL-3.0-or-later
//! Yields with standard errors, and the moments of an implant profile.

use crate::engine::Tally;

#[derive(Clone, Copy, Debug, Default)]
pub struct Summary {
    pub y: f64,
    pub y_se: f64,
    pub r_n: f64,
    pub r_n_se: f64,
    pub r_e: f64,
}

/// `s` is the sputtering pass, `r` the reflection pass, `e0` the ion energy in eV.
///
/// SE(Y) = sqrt((sum k^2 / N - Y^2) / N), k the atoms sputtered by each ion (not binomial: one ion
/// can sputter several). SE(R) = sqrt(R (1 - R) / N). R_E is computed as upstream does:
/// (total reflected energy in eV) / E0 / N. Empty tallies give zeros, never NaN.
pub fn summary(s: &Tally, r: &Tally, e0: f64) -> Summary {
    let mut out = Summary::default();
    if s.n > 0 {
        let n = s.n as f64;
        out.y = s.sputtered as f64 / n;
        let var = (s.sputtered_sq as f64 / n - out.y * out.y).max(0.0);
        out.y_se = (var / n).sqrt();
    }
    if r.n > 0 {
        let n = r.n as f64;
        out.r_n = r.reflected as f64 / n;
        out.r_n_se = (out.r_n * (1.0 - out.r_n) / n).max(0.0).sqrt();
        out.r_e = r.reflected_energy / e0 / n;
    }
    out
}

#[derive(Clone, Copy, Debug)]
pub struct Moments {
    pub n_stopped: u64,
    /// Mean depth (x).
    pub rp: f64,
    /// Population standard deviation of depth.
    pub drp: f64,
    /// Third standardised moment of depth.
    pub skew: f64,
    /// Standard deviation of y.
    pub lat_y: f64,
    /// Mean of the standard deviations of y and z.
    pub lat_yz: f64,
}

/// Moments of the stopped positions, in their units. None when fewer than 2 ions stopped.
pub fn moments(stopped: &[[f32; 3]]) -> Option<Moments> {
    if stopped.len() < 2 {
        return None;
    }
    let n = stopped.len() as f64;
    let mean = |k: usize| stopped.iter().map(|p| p[k] as f64).sum::<f64>() / n;
    let (mx, my, mz) = (mean(0), mean(1), mean(2));
    let (mut m2, mut m3, mut vy, mut vz) = (0.0, 0.0, 0.0, 0.0);
    for p in stopped {
        let d = p[0] as f64 - mx;
        m2 += d * d;
        m3 += d * d * d;
        vy += (p[1] as f64 - my).powi(2);
        vz += (p[2] as f64 - mz).powi(2);
    }
    m2 /= n;
    m3 /= n;
    let drp = m2.sqrt();
    let skew = if m2 > 0.0 { m3 / m2.powf(1.5) } else { 0.0 };
    let (sy, sz) = ((vy / n).sqrt(), (vz / n).sqrt());
    Some(Moments { n_stopped: stopped.len() as u64, rp: mx, drp, skew, lat_y: sy, lat_yz: 0.5 * (sy + sz) })
}
