// SPDX-License-Identifier: GPL-3.0-or-later
//! Empirical sputtering yields at normal incidence.
//!
//! - `yamamura_tawara`: Y. Yamamura and H. Tawara, NIFS-DATA-23 (1995), published as At. Data
//!   Nucl. Data Tables 62, 149 (1996); eqs. 15-22 of the report. Eq. 17 as printed assigns the
//!   alpha* branches the other way round; the report's worked example (He on Au, p. 12) and its
//!   Fig. 1 use the 0.249 branch for M1 <= M2, as here.
//! - `yamamura_1982`: the Matsunami-Yamamura form, ported from upstream RustBCA
//!   `scripts/formulas.py::yamamura` (GPL-3.0).
//!
//! Masses in amu, energies and Us in eV.

fn reduced_energy(z1: f64, m1: f64, z2: f64, m2: f64, e: f64) -> f64 {
    0.03255 / (z1 * z2 * (z1.powf(2.0 / 3.0) + z2.powf(2.0 / 3.0)).sqrt()) * m2 / (m1 + m2) * e
}

/// Thomas-Fermi reduced nuclear stopping, the report's eq. 4.
fn sn_tf(eps: f64) -> f64 {
    3.441 * eps.sqrt() * (eps + 2.718).ln() / (1.0 + 6.355 * eps.sqrt() + eps * (6.882 * eps.sqrt() - 1.708))
}

/// Lindhard electronic stopping coefficient, eq. 20.
fn k_e(z1: f64, m1: f64, z2: f64, m2: f64) -> f64 {
    0.079 * (m1 + m2).powf(1.5) / (m1.powf(1.5) * m2.sqrt()) * z1.powf(2.0 / 3.0) * z2.sqrt()
        / (z1.powf(2.0 / 3.0) + z2.powf(2.0 / 3.0)).powf(0.75)
}

/// Sputtering threshold, eqs. 18-19.
pub fn threshold_tawara(m1: f64, m2: f64, us: f64) -> f64 {
    let gamma = 4.0 * m1 * m2 / (m1 + m2).powi(2);
    if m1 <= m2 { us * (1.0 + 5.7 * m1 / m2) / gamma } else { 6.7 * us / gamma }
}

#[allow(clippy::too_many_arguments)]
pub fn yamamura_tawara(z1: f64, m1: f64, z2: f64, m2: f64, us: f64, q: f64, w: f64, s: f64, e: f64) -> f64 {
    let eth = threshold_tawara(m1, m2, us);
    if !(e > eth) {
        return 0.0;
    }
    let eps = reduced_energy(z1, m1, z2, m2, e);
    let sn = 84.78 * z1 * z2 / (z1.powf(2.0 / 3.0) + z2.powf(2.0 / 3.0)).sqrt() * m1 / (m1 + m2) * sn_tf(eps);
    let r = m2 / m1;
    let alpha = if m1 <= m2 { 0.249 * r.powf(0.56) + 0.0035 * r.powf(1.5) } else { 0.088 * r.powf(-0.15) + 0.165 * r };
    let gamma = w / (1.0 + (m1 / 7.0).powi(3));
    0.042 * q * alpha / us * sn / (1.0 + gamma * k_e(z1, m1, z2, m2) * eps.powf(0.3)) * (1.0 - (eth / e).sqrt()).powf(s)
}

pub fn yamamura_1982(z1: f64, m1: f64, z2: f64, m2: f64, us: f64, q: f64, e: f64) -> f64 {
    let rm2 = m2 / (m1 + m2);
    let rm1 = m1 / (m1 + m2);
    let eps = 0.03255 / (z1 * z2 * (z1.powf(2.0 / 3.0) + z2.powf(2.0 / 3.0)).powf(0.5)) * rm2 * e;
    let k = 8.478 * z1 * z2 / (z1.powf(2.0 / 3.0) + z2.powf(2.0 / 3.0)).powf(0.5) * rm1;
    let a_star = 0.08 + 0.164 * (m2 / m1).powf(0.4) + 0.0145 * (m2 / m1).powf(1.29);
    let eth = (1.9 + 3.8 * (m1 / m2) + 0.134 * (m2 / m1).powf(1.24)) * us;
    if !(e > eth) {
        return 0.0;
    }
    let se = k_e(z1, m1, z2, m2) * eps.sqrt();
    0.42 * a_star * q * k * sn_tf(eps) / us / (1.0 + 0.35 * us * se) * (1.0 - (eth / e).sqrt()).powf(2.8)
}
