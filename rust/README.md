# reVC on Rust: the migration

This directory is where the engine's C++ moves to Rust, one subsystem at
a time. The destination is the whole game; the strategy is strangler-fig
migration - each Rust piece links into `libreVC.so`, does its job behind
a small C ABI, and the matching C++ path stays as a fallback until the
Rust side has proven itself.

```
crates/
  revc-loader/      the data-file loading layer (gta_vc.dat, IDE, IPL, gta3.ini)
  revc-util/        small engine helpers (CDate, CCurves, CRouteNode)
    src/lines.rs    CFileMgr::ReadLine + CFileLoader::LoadLine semantics
    src/gamepath.rs game-root, case-insensitive path resolution (fcaseopen)
    src/datfile.rs  LoadLevel
    src/ide.rs      LoadObjectTypes
    src/ipl.rs      LoadScene
    src/records.rs  typed records + the LoaderSink trait
    src/ffi.rs      the C ABI (records, callbacks, panic fence)
include/
  revc_loader.h     hand-written C headers, layout-verified against ffi.rs
  revc_util.h
PORTING.md          what maps to what, quirks, deliberate differences
```

The engine side of the port lives in `src/core/RustLoader.cpp`: it
implements the Rust callbacks with the same engine calls the original
parsers made. `cmake/RustLoader.cmake` builds the crate with cargo for
each Android ABI and links it in.

## Building

Nothing extra to do - the normal build picks the Rust loader up
automatically when `cargo` is on the `PATH`:

```sh
# once, per machine:
rustup target add aarch64-linux-android armv7-linux-androideabi

cd android/launcher && ./gradlew assembleDebug
```

Without cargo the build falls back to the original C++ loader (a warning
says so). `-DREVC_RUST_FILELOADER=OFF` does the same explicitly.

Host-side checks (no Android SDK needed):

```sh
cd rust
cargo fmt && cargo clippy --all-targets --all-features -- -D warnings && cargo test
```

## Migration status / next steps

| Subsystem | State |
|---|---|
| Data-file text pipeline (dat/IDE/IPL) | **Rust** (revc-loader) |
| gta3.ini parse half | **Rust** (revc-loader) |
| CDate comparisons, CCurves math, CRouteNode table | **Rust** (revc-util) |
| CFileMgr for the remaining text readers (handling.dat, pedstats, script data, carcols, timecyc...) | C++, next candidate: port them onto `GameRoot`/`lines` |
| Bones lookup, WindModifiers (needs the RNG port first) | C++ (deferred: poor FFI boundary today) |
| Binary file formats (TXD, DFF, COL) | C++ |
| IMG archive + `CdStream` async I/O + `Directory` | C++ |
| Save games (`CGenericGameStorage`/`SaveBuf`) | C++ |
| Everything else (world, renderer, peds, audio...) | C++ |

Suggested next increment: move the remaining `CFileMgr::LoadFile`/`ReadLine`
consumers (Zones, Population, VehicleModelInfo colors, Timecycle,
HandlingMgr, PedType, WaterLevel, ScriptDebug) onto the Rust file source,
then delete `myfiles`/`fcaseopen` from the engine. After that the natural
order is COL parsing (pure binary format, easy to test), then the IMG
directory + CdStream, which unlocks porting `CStreaming` itself.
