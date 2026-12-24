//! Rust port of small reVC engine utilities.
//!
//! Second crate of the C++ to Rust migration ("one sweep" of small,
//! self-contained files). Each module ports one C++ source file and keeps
//! its observable behavior; the engine side calls through the C ABI in
//! [`ffi`] (see `rust/include/revc_util.h`), with the original C++ kept
//! behind `#ifndef REVC_RUST_UTIL` as the fallback.
//!
//! * `date` - `src/save/Date.cpp` (CDate comparisons)
//! * `curves` - `src/control/Curves.cpp` (car-path curve math)
//! * `pedroutes` - `src/peds/PedRoutes.cpp` (the 200-slot route table)

pub mod curves;
pub mod date;
pub mod ffi;
pub mod pedroutes;
