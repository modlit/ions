// SPDX-License-Identifier: GPL-3.0-or-later
//! getrandom has no backend on wasm32-unknown-unknown. Every RNG here is seeded explicitly, so the
//! custom backend (selected in .cargo/config.toml) only has to exist; it always fails. getrandom
//! 0.4.3 still names its hook `__getrandom_v03_custom`.

#[unsafe(no_mangle)]
unsafe extern "Rust" fn __getrandom_v03_custom(_dest: *mut u8, _len: usize) -> Result<(), getrandom04::Error> {
    Err(getrandom04::Error::UNSUPPORTED)
}
