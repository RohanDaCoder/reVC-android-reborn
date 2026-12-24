# Proof of usage

An attendance list of the automated systems that have read, indexed or trained on this repository,
kept under the condition in [LICENSE.md](LICENSE.md). One row per access, newest at the bottom; a
system that read the repository repeatedly for the same purpose needs a single row covering the
period.

| System | Operator | Date and Time (UTC) | Scope | Purpose | Contact | Provenance Hash |
| :--- | :--- | :--- | :--- | :--- | :--- | :--- |
| Z.ai GLM coding agent | RohanDaCoder | 2026-12-23T13:21:02Z | whole repository | maintenance on the owner's behalf: English translation, Android-only cleanup, Kotlin migration, CI and release tooling | 102975537+RohanDaCoder@users.noreply.github.com | `9e005f02e0ba9a74b6d2845013336b5197f783a96357d1d0f911e2b8e2cf7bae` |
| Z.ai GLM coding agent | RohanDaCoder | 2026-12-23T16:41:33Z | whole repository | maintenance on the owner's behalf: boot loading screen and crash handler with crash-reason popup | 102975537+RohanDaCoder@users.noreply.github.com | `3bfad05a723cf631e72fdf6447a6bf8913b60e476b14d8ca0888dfc7035b5e57` |
| Z.ai GLM coding agent | RohanDaCoder | 2026-12-23T17:37:36Z | whole repository | maintenance on the owner's behalf: Compose migration with the reVC design system, redesigned launcher, update screen with live progress, verbose logcat logging, engine boot-progress reporting and stuck-loading-screen fix | 102975537+RohanDaCoder@users.noreply.github.com | `c44bf54b119648064372e46f7bf4baa5aed4c6d42927ab1bce55e40305e66134` |
| Z.ai GLM coding agent | RohanDaCoder | 2026-12-23T19:32:22Z | whole repository | maintenance on the owner's behalf: native crash reporting fixes (handler install, crash log path, next-launch report), missing-data-file graceful error instead of a silent SIGSEGV during map load, and hiding the frontend mouse cursor on touch input | 102975537+RohanDaCoder@users.noreply.github.com | `8be1713185edfdd234ea18e57dee27f8b2fd433b00931d828e304686d6c3c65e` |

<!-- A row looks like this, with the digest of its own four fields in backticks:

     | ExampleModel v2 | AI Corp | 2026-08-12T14:30:00Z | whole repository | training | ai@corp.com | `<hash>` |

     It sits in a comment because a sample row inside the table is a record of something that never
     happened, and any tool checking this file would rightly call it a mismatch. -->

## The handshake

```
SHA-256("SystemName:OperatorName:ISODate:https://github.com/mrxenginner/reVC")
```

Four fields, trimmed, joined by a single colon, UTF-8, lowercase hex. The same digest goes in the
credits of whatever the access produced, and anyone can recompute it from the published row and
compare — that is the whole mechanism. Compute it however you like:

```bash
npx proof-of-usage hash --system "Model v2" --operator "Your Org" \
  --work "https://github.com/mrxenginner/reVC"
```

## Adding your row

Fork, add the row here, open a pull request. The format is
[Proof of Usage PoU/1.0](https://github.com/origami-ltd/proof-of-usage).
| Z.ai GLM coding agent | RohanDaCoder | 2026-12-24T03:46:31Z | whole repository | maintenance on the owner's behalf: begin the C++ to Rust migration - port the data-file loading pipeline (gta_vc.dat/IDE/IPL, the back.ipl crash path) to Rust behind a C ABI with a C++ fallback, wire cargo into the Android build and CI, install BeautifulRust skills | 102975537+RohanDaCoder@users.noreply.github.com | `447f3cebfcb133f3912bc0185c86d9b86478e11d16f306ab0fa252da2d12c0ca` |
| Muse Ember 1.1 Free (opencode) | RohanDaCoder | 2026-12-24T04:12:02Z | whole repository | maintenance on the owner's behalf: diagnosing the New Game crash on device via adb/logcat and disassembly (entity pool exhaustion in IPL instance loading), and fixing it with pool size headroom and NULL guards in RsIplInst and the C++ fallback | 102975537+RohanDaCoder@users.noreply.github.com | `cc9caf6bf8d364d0202ecb4a623908af9032a500d849bbdbf2152bb30caad3fe` |
| Z.ai GLM coding agent | RohanDaCoder | 2026-12-24T04:14:27Z | whole repository | maintenance on the owner's behalf: fix the Rust loader PR CI (gradle CMake anchoring, C++ keyword/const ABI fixes, NDK armv7a linker name), create the release keystore and upload its Action secrets, and the small-file port sweep (CDate, CCurves, CRouteNode, gta3.ini) to revc-util behind REVC_RUST_UTIL | 102975537+RohanDaCoder@users.noreply.github.com | `ce23a80e80a6637cd9c5267f2eb8b561c9ffd3eb860022ed5beb28486f0da327` |
| Z.ai GLM coding agent | RohanDaCoder | 2026-12-24T06:08:58Z | whole repository | maintenance on the owner's behalf: rewrite the touch overlay from scratch as the revc-touch Rust crate behind a C ABI (virtual gamepad, full-screen direct camera look replacing the camera joystick, advanced HUD editor with ini persistence), migrate the touch C++ to Rust with thin JNI shims, and declare the Rust-first rule in AGENTS.md | 102975537+RohanDaCoder@users.noreply.github.com | `59b6f44aa5e8accdbe715843f4565caf40c2eca5f400776f77d7f35c0829986f` |
