# ions

RustBCA, unmodified and pinned, wrapped to run in a browser: sputtering, reflection and implantation profiles.

This is the engine behind [ions](https://modlit.io/ions/), which runs in the browser as WebAssembly, with nothing to install. The write-up is at [modlit.io/projects/ions](https://modlit.io/projects/ions/): *At 1 keV, helium sputters 2.7 times as much tungsten at 75° as head-on*.

Built on [RustBCA](https://github.com/lcpp-org/RustBCA).

## How it's checked

Bit for bit with upstream RustBCA: its README example and 15 reference runs give identical counts in WebAssembly. The scripts in `reference/` reproduce the comparison; `page_check.py` tests the app's page on the site and needs the site's files, the rest run from this repository.

## Build

You need Rust (via [rustup](https://rustup.rs)) and the WebAssembly target:

```
rustup target add wasm32-unknown-unknown
cargo test --release
cargo build --release --target wasm32-unknown-unknown
```

The engine is then `target/wasm32-unknown-unknown/release/ions.wasm`, the file the page loads.

## Licence

GPL-3.0-or-later, see [LICENSE](LICENSE). RustBCA itself is GPL-3.0 and is pulled in unmodified at the pinned commit in `Cargo.toml`.
