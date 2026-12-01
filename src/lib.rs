// SPDX-License-Identifier: GPL-3.0-or-later
//! ions: upstream RustBCA (unmodified, pinned) driven one ion at a time for a browser page.

pub mod engine;
pub mod stats;
pub mod yamamura;
pub mod exports;

#[cfg(target_arch = "wasm32")]
mod getrandom_stub;

#[cfg(test)]
mod tests;
