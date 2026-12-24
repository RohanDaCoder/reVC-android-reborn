# Porting notes: revc-loader

What was ported, what maps to what, what deliberately differs, and which
quirks are load-bearing. Written to be checked against
`src/core/FileMgr.cpp` and `src/core/FileLoader.cpp`.

## Scope

Ported (the text pipeline that loads everything "New Game" needs):

| Original | Rust |
|---|---|
| `CFileMgr::ReadLine` + `CFileLoader::LoadLine` | `lines::lines` |
| `fcaseopen`/`casepath` path resolution (game root, case-insensitive) | `gamepath::GameRoot` |
| `CFileLoader::LoadLevel` (gta_vc.dat / default.dat) | `datfile::load_level` |
| `CFileLoader::LoadObjectTypes` (IDE: OBJS/TOBJ/WEAP/HIER/CARS/PEDS/PATH/2dFX) | `ide::load_object_types` |
| `CFileLoader::LoadScene` (IPL: INST/ZONE/CULL/PICK/OCCL/PATH) | `ipl::load_scene` |
| per-line `sscanf` parsers (`LoadObject`, `LoadVehicleObject`, ...) | `records` + parse functions |
| `OpenDataFileOrHalt` open failure (visible error + halt) | `revc_rs_load_level` returns -1; `RustLoader.cpp` shows the engine error and parks |

Not ported (still C++, untouched):

* binary formats - TXD/DFF loading (`LoadTexDictionary`, `LoadModelFile`,
  `LoadClumpFile`), collision (`LoadCollisionFile*`/`LoadCollisionModel`),
  the IMG archive and `CdStream` async reads, `Directory`,
* every other `CFileMgr` consumer (handling.dat, ped data, script files,
  save games, ...). `CFileMgr` itself stays the C++ 20-slot fd table; the
  Rust loader resolves paths against `STORAGE_ROOT` directly instead of
  the process-wide `chdir` dance, which is the effective Android behavior
  for the dat/IDE/IPL chain anyway (every path in those files is
  game-root relative).
* `ReloadPaths` / `ReloadObjectTypes` / `ReLoadScene` (unused on Android;
  `ReLoadScene` is marked "unused mobile function - crashes" upstream).

## API mapping (engine work stays in C++)

`LoaderSink` (Rust, `records.rs`) is implemented over C callbacks in
`RustLoader.cpp` (`RevcLoaderCallbacks`, `rust/include/revc_loader.h`):

| Rust callback | C++ engine work (same as the original body) |
|---|---|
| `first_ipl` | the `objectsLoaded` block: `CObjectData::Initialise`, `CStreaming::Init`, `CColStore::LoadAllCollision`, anim index conversion |
| `texdict`/`colfile`/`modelfile`/`hierfile`/`splash`/`cdimage`/`image_path` | the dat directives' engine calls |
| `ide_obj`/`ide_tobj` | `CModelInfo::AddSimpleModel`/`AddTimeModel` + flags + `MatchModelString` |
| `ide_weap`/`ide_hier`/`ide_car`/`ide_ped` | the WEAP/HIER/CARS/PEDS bodies |
| `ide_path_header` + `ide_path_node` | `ThePaths::Store*` (attached vs detached by header, ped vs car by kind, water by kind 2) |
| `ide_2dfx` | `Load2dEffect` body incl. particle txd push/pop and the `LIGHTFLAG_FOG_ALWAYS` fixup |
| `ide_done` | the `SetupBigBuilding(min, max)` loop |
| `ipl_inst` | `LoadObjectInstance` body (entity creation, world add, the nil-col-model check) |
| `ipl_zone`/`ipl_cull`/`ipl_occl`/`ipl_pick` | `CreateZone` / `AddCullZone` / `AddOne` / discard |

## Test mapping

The original has no tests, so these are characterization tests written
from the behavior (rust-port skill step 2):

* `lines.rs` tests - `CFileMgr::ReadLine`/`LoadLine` semantics: CRLF
  collapse, lone `\r` -> space, control/comma -> space, leading trim,
  255-byte line split, trailing-newline space, EOF without newline.
* `tokens.rs` tests - `sscanf` prefix semantics for `%d`/`%x`/`%f`
  (signs, `.5`, `1.`, exponents, `inf`/`nan`, trailing garbage, wrap),
  quoted-string scanning incl. unterminated.
* `gamepath.rs` tests - case-insensitive resolution, directory case
  correction, separator variants.
* `tests/integration.rs`:
  * `dat_directives_dispatch_in_order` - every dat directive + `EXIT`.
  * `first_ipl_fires_once_before_the_first_scene`.
  * `back_ipl_style_level` - the regression for the reported crash: a
    Vice-City-shaped dat+IDE+IPL set with every section, plus malformed
    lines (no-number OBJS line, unterminated 2dFX quote) that are now
    skipped with warnings instead of UB.
  * `missing_files_fail_with_a_named_error` - the OpenDataFileOrHalt path.
* `ffi.rs` tests - the C callback bridge round trip, error buffer
  truncation.
* `examples/layout_probe.rs` + `scripts/layout_probe.c` (repo scripts, not
  shipped) - verified sizeof/offsetof agreement between the C header and
  the `#[repr(C)]` twins on x86-64 (95/95 entries).

## Deliberate differences (crash-class fixes)

Everything in this section is a place where the original was undefined
behavior and the port picks a defined behavior. On well-formed stock
Vice City data none of these paths differ.

1. **Unchecked `sscanf` results with uninitialized use.** The originals
   ignored the match count in WEAP/HIER/CARS/PEDS/2dFX (and partially in
   OBJS/TOBJ/PATH nodes), then used the uninitialized stack variables.
   The port skips the line with a logged `Warn`.
2. **Unparsable OBJS/TOBJ still count as id 0** in the `ide_done`
   min/max - that part is preserved on purpose (the original returned 0
   from `LoadObject` and its caller fed that to `SetupBigBuilding`).
3. **`numObjs` outside 1..3** left distances uninitialized (UB); the
   port treats the line as unparsable (returns the same "id 0" quirk).
4. **Unterminated quotes in a 2dFX light line** made the original scan
   past the NUL terminator; the port returns `None` and skips the line.
5. **A 2dFX line for an undefined model id** dereferenced a nil modelinfo;
   `RsIde2dfx` logs and skips instead (consistent with the fork's earlier
   nil-safety fixes).
6. **Overlong names.** The original `strcpy`'d e.g. a 32-byte gamename
   token into `m_gameName[10]`; the glue truncates with `snprintf`
   (CreateZone/FindPedType/GetPedStatType likewise get bounded copies).
   Rust itself keeps names unbounded and does no truncation.
7. **`numObjs`-dependent tail fields** (distances beyond the count,
   missing flags/times) are zero, where the original read stale stack
   bytes. Real files always carry all fields.
8. **The dat keyword match is token-exact** where the original used
   fixed-offset slicing (`line + 10` etc.). Well-formed files are
   identical; doubled spaces now parse instead of slicing garbage.
   The value keeps interior spaces and is right-trimmed, matching what
   `casepath`'s `trim` did with the trailing newline-space.
9. **MEMID accounting granularity**: the original bracketed whole
   scenes with `MEMID_WORLD`; the port brackets per instance record.
   No-op unless `USE_CUSTOM_ALLOCATOR` is on.
10. **Entity pool exhaustion during IPL inst load.** The building/dummy/
    treadable pools are fixed-size and their `operator new` is nothrow:
    a full pool returns nil, and the original inst body dereferenced it
    unconditionally (`SetModelIndexNoCreate` on nil). On modded data
    packs that exceed the vanilla caps this was the reported "crashes
    when clicking New Game" SIGSEGV at NULL+0x6A during `back.IPL` load.
    `RsIplInst` skips the instance on nil instead (the C++ fallback got
    the same guard), and the caps in `config.h` were raised (buildings
    7000->8500, dummies 2340->4500, treadables 1->256).
11. **Short CARS lines.** Stock `default.ide` writes boats/helicopters
    with eleven tokens and planes with twelve (no `misc`/`wheelScale`
    tail); the original's partial `sscanf` accepted them. Requiring all
    thirteen skipped every boat/plane/heli vehicle model, and the first
    `carcols.dat` entry naming one then crashed `LoadVehicleColours` on
    a nil modelinfo (its `assert(mi)` is compiled out of release). The
    port requires eleven fields and defaults the tail to zero, and
    `LoadVehicleColours` now skips unknown models instead of
    dereferencing nil.

## Preserved quirks (do not "fix")

* Vehicle class `ignore`: sets `m_vehicleClass = -1` and returns before
  `AddToCarArray`/frequency, exactly like the original.
* `VEHICLE_TYPE_PLANE` forces `m_wheelScale = 1.0` and ignores the parsed
  scale; bikes take `misc` as steer angle; cars as wheel id.
* Attached car path nodes store `width = 0`.
* Ped `carsCanDrive` parses as **hex** (`%x` in the original).
* Path group headers are `type id modelname` (type first); nodes after a
  header are counted to twelve regardless of content.
* Section keywords are lowercase and matched as line prefixes, so a line
  starting `end...` ends a section.
* A `2dFX` effect with an unknown type (>= 4) creates the effect with
  base fields only.
* `LoadLine` turns the trailing newline into a trailing space and keeps
  it; lines longer than 255 bytes split instead of truncating.
* The effect type is truncated to a byte before the kind switch, like
  `effect->type` being `uint8`.

## Verification

* `cargo fmt` - clean.
* `cargo clippy --all-targets --all-features -- -D warnings` - clean.
* `cargo test` - 19 unit + 5 integration tests, all passing
  (toolchain: rustc 1.100.1).
* `cargo doc --no-deps` - builds.
* C/C++ side cannot be compiled in this environment (needs the Android
  NDK + librw); verified by the GitHub Actions Android CI build, which
  now installs Rust and links `librevc_loader.a` into both ABIs.

## Layout check

If a record changes, re-run both probes and diff (they print identical
lines):

```sh
gcc -I rust/include scripts/layout_probe.c -o /tmp/layout_c && /tmp/layout_c > /tmp/c.txt
(cd rust && cargo run --quiet --example layout_probe > /tmp/rs.txt)
diff /tmp/c.txt /tmp/rs.txt   # expect only the RevcZoneRecord.type/kind name
```

---

# Porting notes: revc-util (the small-file sweep)

The second churn of the migration: a sweep of small, low-coupling C++
files, each ported behind `REVC_RUST_UTIL` (linked when cargo is
available) with the original bodies kept as the fallback.

## Scope

| Original | Rust | Where |
|---|---|---|
| `src/core/IniFile.cpp` (parse half) | `load_ini` | `revc-loader/src/inifile.rs` (a data file, so it lives with the loader) |
| `src/save/Date.cpp` (`operator>`/`<`/`==`) | `cmp` over an ABI twin | `revc-util/src/date.rs` |
| `src/control/Curves.cpp` | `speed_scale_factor`, `curve_point` | `revc-util/src/curves.rs` |
| `src/peds/PedRoutes.cpp` (whole table) | `pedroutes` (Mutex-protected 200-slot static) | `revc-util/src/pedroutes.rs` |

Not ported from the same size bracket, deliberately: `TimeStep.cpp`
(constants only), `Lists.cpp` (pool allocators), `Rect.cpp` /
`TimeModelInfo.cpp` / `WeaponModelInfo.cpp` (inline value types and pool
objects where an FFI hop adds nothing), `PowerPoints.cpp` (empty stubs),
`obrstr.cpp` (debug console buffer), `Bones.cpp` (a lookup table; porting
would duplicate it behind an FFI hop), `WindModifiers.cpp` (camera+RNG
globals), `ModelIndices.cpp` (an X-macro over ~200 engine globals).

## Deliberate differences

1. **Out-of-range `CRouteNode` indices** were unchecked `gaRoutes[point]`
   (undefined behavior): they now read as no route (-1) / zero position.
   `PedAI` already bounds-checks the reads it makes.
2. **A full route table** (`AddRoutePoint` with all 200 slots taken)
   wrote out of bounds without `FIX_BUGS`; it drops the point in both
   modes now.
3. **`RemoveRoute`** implements the `FIX_BUGS` memmove shift only (this
   fork builds with `FIX_BUGS`); the old overlapping copy is gone with
   the fallback path.
4. **`gta3.ini` with a single line**: the original re-`sscanf`'d the
   stale buffer for the second value (reading line one again); the port
   keeps the default for a missing second line.
5. **The ini clamp** uses `f32::clamp` (0.5, 3.0), which - like the
   engine's `Min(3.0f, Max(0.5f, v))` macros - passes a NaN through
   instead of clamping it.
6. `CDate`'s constructor and `PopulateDateFields` stay C++ (plain field
   writes); only the comparisons cross the ABI, guarded by a
   `static_assert(sizeof(CDate) == sizeof(RevcDate))`.

## Test mapping

* `date.rs` - the field-precedence chain (each of the six fields decides
  before the next), equality across all fields.
* `curves.rs` - the dot-product branch (`dp > 0.9`), the cross term
  (line-to-line offset, not point offset), linear interpolation on a
  straight road, and the out "direction" being a speed (100 m over 10 s
  = 10 m/s); `FIX_BUGS` only moves the boundary comparison.
* `pedroutes.rs` - add/read/remove semantics incl. the shift and the
  freed tail, neutral out-of-range reads, full-table drop. One
  sequential test because the table is a shared static.
* `inifile.rs` - both lines parse, clamping both directions, missing
  file, unparsable and empty lines, only the first two lines counting.
* `ffi.rs` tests in both crates - the C ABI round trip.

## Verification

* `cargo fmt` / `cargo clippy --all-targets --all-features -- -D warnings`
  clean; `cargo test` 40 tests green (toolchain: rustc 1.100.1).
* Host `g++ -fsyntax-only` passes for all four C++ shims in BOTH paths
  (with and without `REVC_RUST_UTIL`), against the real engine headers.
* Android CI compiles and links both ABIs.
