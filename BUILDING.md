# Building

## What's here

- `crates/dictionary`: the app
- `crates/words`: looks words up in a file, reading only a little of it
- `crates/kit`: starting up, saving, shortcuts, and text you can press words in
- `crates/rig`: a stand-in for the display, for tests
- `tools`: builds the dictionaries from their sources
- `packages`: the app's package, and one for each dictionary

## How

- The dictionaries: `sh tools/data.sh`, which says what it needs
- Tests, once those are built: `cargo test`
- A package: `breadpkg build .` in its folder in `packages`. The app's needs cargo-bread, cargo-zigbuild, Zig and nightly Rust; see bread-app's README
