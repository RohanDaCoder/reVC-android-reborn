//! The C ABI the engine links against (`rust/include/revc_loader.h`).
//!
//! Everything unsafe in this crate lives here: argument checks, the
//! record conversion with its name arena, and the panic fence. The C side
//! owns the callbacks; a missing callback is a no-op, like the original's
//! unconditional calls into engine code.

use std::ffi::CStr;
use std::ffi::CString;
use std::os::raw::{c_char, c_int};
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::PathBuf;
use std::sync::Mutex;

use crate::datfile;
use crate::error::LoadError;
use crate::gamepath::GameRoot;
use crate::records::{EffectData, LoaderSink, LogLevel, PathKind, VehicleClass, VehicleKind};

/// Vehicle body kinds, matching `REVC_VEHICLE_KIND_*` in the header.
mod vehicle_kind_code {
    pub const CAR: u8 = 0;
    pub const BOAT: u8 = 1;
    pub const TRAIN: u8 = 2;
    pub const HELI: u8 = 3;
    pub const PLANE: u8 = 4;
    pub const BIKE: u8 = 5;
}

/// Vehicle traffic classes, matching `REVC_VEHICLE_CLASS_*` in the header.
mod vehicle_class_code {
    pub const NORMAL: u8 = 0;
    pub const POOR_FAMILY: u8 = 1;
    pub const RICH_FAMILY: u8 = 2;
    pub const EXECUTIVE: u8 = 3;
    pub const WORKER: u8 = 4;
    pub const BIG: u8 = 5;
    pub const TAXI: u8 = 6;
    pub const MOPED: u8 = 7;
    pub const MOTORBIKE: u8 = 8;
    pub const LEISURE_BOAT: u8 = 9;
    pub const WORKER_BOAT: u8 = 10;
    pub const IGNORE: u8 = 11;
    pub const OTHER: u8 = 255;
}

/// 2d-effect payload kinds, matching `REVC_2DFX_*` in the header.
mod fx_kind_code {
    pub const LIGHT: u8 = 0;
    pub const PARTICLE: u8 = 1;
    pub const ATTRACTOR: u8 = 2;
    pub const PED_ATTRACTOR: u8 = 3;
    pub const OTHER: u8 = 255;
}

// FFI record twins. Field order and types mirror the C header exactly.

#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub struct RevcObjRecord {
    pub id: i32,
    pub model: *const c_char,
    pub txd: *const c_char,
    pub num_objs: i32,
    pub dist: [f32; 3],
    pub flags: u32,
    pub damaged: i32,
}

#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub struct RevcTimeObjRecord {
    pub obj: RevcObjRecord,
    pub time_on: i32,
    pub time_off: i32,
}

#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub struct RevcWeaponRecord {
    pub id: i32,
    pub model: *const c_char,
    pub txd: *const c_char,
    pub anim_file: *const c_char,
    pub dist: f32,
}

#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub struct RevcHierRecord {
    pub id: i32,
    pub model: *const c_char,
    pub txd: *const c_char,
}

#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub struct RevcVehicleRecord {
    pub id: i32,
    pub model: *const c_char,
    pub txd: *const c_char,
    pub anim_file: *const c_char,
    pub handling_id: *const c_char,
    pub game_name: *const c_char,
    pub kind: u8,
    pub vclass: u8,
    pub frequency: u32,
    pub level: i32,
    pub comp_rules: u32,
    pub misc: i32,
    pub wheel_scale: f32,
}

#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub struct RevcPedRecord {
    pub id: i32,
    pub model: *const c_char,
    pub txd: *const c_char,
    pub ped_type: *const c_char,
    pub ped_stats: *const c_char,
    pub anim_group: *const c_char,
    pub cars_can_drive: i32,
    pub anim_file: *const c_char,
    pub radio1: i32,
    pub radio2: i32,
}

#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub struct RevcPathHeaderRecord {
    pub kind: u8,
    pub detached: u8,
    pub id: i32,
    pub model: *const c_char,
}

#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub struct RevcPathNodeRecord {
    pub node: u8,
    pub n_type: i32,
    pub next: i32,
    pub cross: i32,
    pub x: f32,
    pub y: f32,
    pub z: f32,
    pub width: f32,
    pub num_left: i32,
    pub num_right: i32,
    pub speed: i32,
    pub flags: i32,
    pub spawn_rate: f32,
}

#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub struct Revc2dEffectRecord {
    pub id: i32,
    pub pos: [f32; 3],
    pub r: i32,
    pub g: i32,
    pub b: i32,
    pub a: i32,
    pub effect_type: u8,
    pub kind: u8,
    pub corona: *const c_char,
    pub shadow: *const c_char,
    pub light_dist: f32,
    pub light_range: f32,
    pub light_size: f32,
    pub light_shadow_size: f32,
    pub light_shadow_intensity: i32,
    pub light_type: i32,
    pub light_road_reflection: i32,
    pub light_flare: i32,
    pub light_flags: i32,
    pub particle_type: i32,
    pub particle_dir: [f32; 3],
    pub particle_scale: f32,
    pub attractor_type: i32,
    pub attractor_dir: [f32; 3],
    pub attractor_probability: i32,
    pub pedattr_type: i32,
    pub pedattr_queue_dir: [f32; 3],
    pub pedattr_use_dir: [f32; 3],
}

#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub struct RevcInstanceRecord {
    pub id: i32,
    pub name: *const c_char,
    pub has_area: u8,
    pub area: f32,
    pub trans: [f32; 3],
    pub scale: [f32; 3],
    pub axis: [f32; 3],
    pub angle: f32,
}

#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub struct RevcZoneRecord {
    pub name: *const c_char,
    pub kind: i32,
    pub min: [f32; 3],
    pub max: [f32; 3],
    pub level: i32,
}

#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub struct RevcCullZoneRecord {
    pub pos: [f32; 3],
    pub min: [f32; 3],
    pub max: [f32; 3],
    pub flags: i32,
    pub wanted_level_drop: i32,
}

#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub struct RevcPickupRecord {
    pub id: i32,
    pub pos: [f32; 3],
}

#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub struct RevcOcclusionRecord {
    pub pos: [f32; 3],
    pub width: f32,
    pub length: f32,
    pub height: f32,
    pub angle: f32,
}

/// The engine's callback table; field order mirrors the C header. A null
/// function pointer is a no-op.
#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub struct RevcLoaderCallbacks {
    pub log: Option<unsafe extern "C" fn(level: c_int, message: *const c_char)>,
    pub loading_file: Option<unsafe extern "C" fn(path: *const c_char)>,
    pub image_path: Option<unsafe extern "C" fn(path: *const c_char)>,
    pub texdict: Option<unsafe extern "C" fn(name: *const c_char)>,
    pub colfile: Option<unsafe extern "C" fn(path: *const c_char)>,
    pub modelfile: Option<unsafe extern "C" fn(path: *const c_char)>,
    pub hierfile: Option<unsafe extern "C" fn(path: *const c_char)>,
    pub splash: Option<unsafe extern "C" fn()>,
    pub cdimage: Option<unsafe extern "C" fn(path: *const c_char)>,
    pub first_ipl: Option<unsafe extern "C" fn()>,
    pub ide_obj: Option<unsafe extern "C" fn(record: *const RevcObjRecord)>,
    pub ide_tobj: Option<unsafe extern "C" fn(record: *const RevcTimeObjRecord)>,
    pub ide_weap: Option<unsafe extern "C" fn(record: *const RevcWeaponRecord)>,
    pub ide_hier: Option<unsafe extern "C" fn(record: *const RevcHierRecord)>,
    pub ide_car: Option<unsafe extern "C" fn(record: *const RevcVehicleRecord)>,
    pub ide_ped: Option<unsafe extern "C" fn(record: *const RevcPedRecord)>,
    pub ide_path_header: Option<unsafe extern "C" fn(record: *const RevcPathHeaderRecord)>,
    pub ide_path_node: Option<unsafe extern "C" fn(record: *const RevcPathNodeRecord)>,
    pub ide_2dfx: Option<unsafe extern "C" fn(record: *const Revc2dEffectRecord)>,
    pub ide_done: Option<unsafe extern "C" fn(min_id: c_int, max_id: c_int)>,
    pub ipl_inst: Option<unsafe extern "C" fn(record: *const RevcInstanceRecord)>,
    pub ipl_zone: Option<unsafe extern "C" fn(record: *const RevcZoneRecord)>,
    pub ipl_cull: Option<unsafe extern "C" fn(record: *const RevcCullZoneRecord)>,
    pub ipl_pick: Option<unsafe extern "C" fn(record: *const RevcPickupRecord)>,
    pub ipl_occl: Option<unsafe extern "C" fn(record: *const RevcOcclusionRecord)>,
}

/// The game root set by [`revc_rs_init`].
static ROOT: Mutex<Option<PathBuf>> = Mutex::new(None);

/// Sets the game root (the engine passes `CFileMgr::GetRootDirName()`,
/// i.e. `STORAGE_ROOT`).
///
/// # Safety
/// `root` must be a valid NUL-terminated C string or null.
#[no_mangle]
pub unsafe extern "C" fn revc_rs_init(root: *const c_char) {
    let root = if root.is_null() {
        PathBuf::new()
    } else {
        // SAFETY: caller guarantees a valid NUL-terminated string.
        unsafe { CStr::from_ptr(root) }
            .to_string_lossy()
            .into_owned()
            .into()
    };
    if let Ok(mut guard) = ROOT.lock() {
        *guard = Some(root);
    }
}

/// Loads a `.dat` level file and everything it references.
///
/// Returns 0 on success; on failure fills `err` (up to `err_len` bytes,
/// always NUL-terminated when `err_len` > 0) with the reason and returns
/// -1. The only failure is an unreadable file, the equivalent of the
/// original `OpenDataFileOrHalt` path.
///
/// # Safety
/// `dat_path` must be a valid NUL-terminated C string; `callbacks` must be
/// null or a valid, caller-owned table for the duration of the call; any
/// pointer passed to a callback is only valid for that callback.
#[no_mangle]
pub unsafe extern "C" fn revc_rs_load_level(
    dat_path: *const c_char,
    callbacks: *const RevcLoaderCallbacks,
    err: *mut c_char,
    err_len: usize,
) -> c_int {
    if dat_path.is_null() {
        // SAFETY: err is the caller-provided buffer, valid or null.
        unsafe { write_err(err, err_len, "revc_rs_load_level: dat_path is null") };
        return -1;
    }
    // SAFETY: checked non-null above.
    let path = unsafe { CStr::from_ptr(dat_path) }
        .to_string_lossy()
        .into_owned();
    if callbacks.is_null() {
        // SAFETY: err is the caller-provided buffer, valid or null.
        unsafe { write_err(err, err_len, "revc_rs_load_level: callbacks is null") };
        return -1;
    }
    // SAFETY: caller guarantees the table is valid for the call, and it
    // was checked non-null above.
    let mut sink = CbsSink::new(unsafe { &*callbacks });
    let result = fenced(err, err_len, || {
        let root = ROOT
            .lock()
            .ok()
            .and_then(|guard| guard.clone())
            .unwrap_or_default();
        let mut files = GameRoot::new(root);
        datfile::load_level(&mut files, &path, &mut sink)
    });
    result
}

/// Runs a fallible closure, turning a panic into a `-1` with a message.
///
/// Used by the C entry points so a Rust bug can never unwind into C.
fn fenced<F: FnOnce() -> Result<(), LoadError>>(err: *mut c_char, err_len: usize, f: F) -> c_int {
    match catch_unwind(AssertUnwindSafe(f)) {
        Ok(Ok(())) => 0,
        Ok(Err(e)) => {
            // SAFETY: err is the caller-provided buffer, valid or null.
            unsafe { write_err(err, err_len, &e.to_string()) };
            -1
        }
        Err(panic) => {
            let message = panic
                .downcast_ref::<&str>()
                .map(|s| (*s).to_string())
                .or_else(|| panic.downcast_ref::<String>().cloned())
                .unwrap_or_else(|| "rust loader panicked".to_string());
            // SAFETY: err is the caller-provided buffer, valid or null.
            unsafe { write_err(err, err_len, &format!("rust loader panicked: {message}")) };
            -1
        }
    }
}

/// Copies `message` into the C error buffer with NUL termination.
///
/// # Safety
/// `err` must be null or a writable buffer of `err_len` bytes.
unsafe fn write_err(err: *mut c_char, err_len: usize, message: &str) {
    if err.is_null() || err_len == 0 {
        return;
    }
    let bytes = message.as_bytes();
    let cap = err_len - 1;
    let take = bytes.len().min(cap);
    // SAFETY: the buffer is `err_len` bytes and we write at most
    // `err_len - 1` bytes plus a NUL.
    let out = unsafe { std::slice::from_raw_parts_mut(err.cast::<u8>(), err_len) };
    out[..take].copy_from_slice(&bytes[..take]);
    out[take] = 0;
}

/// Bridges a C callback table into the safe [`LoaderSink`].
struct CbsSink<'a> {
    cbs: &'a RevcLoaderCallbacks,
    /// C strings for record names; pushed during the whole load so the
    /// pointers stay valid across callbacks.
    arena: Vec<CString>,
}

impl<'a> CbsSink<'a> {
    fn new(cbs: &'a RevcLoaderCallbacks) -> Self {
        CbsSink {
            cbs,
            arena: Vec::new(),
        }
    }

    /// Interns `bytes` as a C string in the arena and returns its pointer.
    fn c_bytes(&mut self, bytes: &[u8]) -> *const c_char {
        // LoadLine normalization removes NUL bytes; filter defensively
        // anyway because a NUL would truncate the C string silently.
        let cleaned: Vec<u8> = bytes.iter().copied().filter(|&b| b != 0).collect();
        match CString::new(cleaned) {
            Ok(s) => {
                self.arena.push(s);
                // The arena keeps the CString alive as long as this sink,
                // i.e. the whole load call.
                self.arena.last().expect("just pushed").as_ptr()
            }
            Err(_) => b"\0".as_ptr().cast(),
        }
    }

    fn call_path(&mut self, path: &[u8], f: Option<unsafe extern "C" fn(*const c_char)>) {
        if let Some(f) = f {
            let ptr = self.c_bytes(path);
            // SAFETY: arena-backed pointer.
            unsafe { f(ptr) };
        }
    }
}

impl LoaderSink for CbsSink<'_> {
    fn log(&mut self, level: LogLevel, message: &str) {
        if let Some(f) = self.cbs.log {
            let code = match level {
                LogLevel::Debug => 0,
                LogLevel::Info => 1,
                LogLevel::Warn => 2,
                LogLevel::Error => 3,
            };
            let ptr = self.c_bytes(message.as_bytes());
            // SAFETY: arena-backed pointer.
            unsafe { f(code, ptr) };
        }
    }

    fn loading_file(&mut self, path: &[u8]) {
        self.call_path(path, self.cbs.loading_file);
    }

    fn image_path(&mut self, path: &[u8]) {
        self.call_path(path, self.cbs.image_path);
    }

    fn texdict(&mut self, name: &[u8]) {
        self.call_path(name, self.cbs.texdict);
    }

    fn colfile(&mut self, path: &[u8]) {
        self.call_path(path, self.cbs.colfile);
    }

    fn modelfile(&mut self, path: &[u8]) {
        self.call_path(path, self.cbs.modelfile);
    }

    fn hierfile(&mut self, path: &[u8]) {
        self.call_path(path, self.cbs.hierfile);
    }

    fn splash(&mut self) {
        if let Some(f) = self.cbs.splash {
            // SAFETY: plain call with no arguments.
            unsafe { f() };
        }
    }

    fn cdimage(&mut self, path: &[u8]) {
        self.call_path(path, self.cbs.cdimage);
    }

    fn first_ipl(&mut self) {
        if let Some(f) = self.cbs.first_ipl {
            // SAFETY: plain call with no arguments.
            unsafe { f() };
        }
    }

    fn ide_obj(&mut self, record: &crate::records::ObjRecord) {
        if let Some(f) = self.cbs.ide_obj {
            let model = self.c_bytes(&record.model);
            let txd = self.c_bytes(&record.txd);
            let ffi = RevcObjRecord {
                id: record.id,
                model,
                txd,
                num_objs: record.num_objs,
                dist: record.dist,
                flags: record.flags,
                damaged: record.damaged,
            };
            // SAFETY: the record is stack-lived for the call and all its
            // pointers are arena-backed.
            unsafe { f(&ffi) };
        }
    }

    fn ide_tobj(&mut self, record: &crate::records::TimeObjRecord) {
        if let Some(f) = self.cbs.ide_tobj {
            let model = self.c_bytes(&record.obj.model);
            let txd = self.c_bytes(&record.obj.txd);
            let ffi = RevcTimeObjRecord {
                obj: RevcObjRecord {
                    id: record.obj.id,
                    model,
                    txd,
                    num_objs: record.obj.num_objs,
                    dist: record.obj.dist,
                    flags: record.obj.flags,
                    damaged: record.obj.damaged,
                },
                time_on: record.time_on,
                time_off: record.time_off,
            };
            // SAFETY: same as ide_obj.
            unsafe { f(&ffi) };
        }
    }

    fn ide_weap(&mut self, record: &crate::records::WeaponRecord) {
        if let Some(f) = self.cbs.ide_weap {
            let model = self.c_bytes(&record.model);
            let txd = self.c_bytes(&record.txd);
            let anim_file = self.c_bytes(&record.anim_file);
            let ffi = RevcWeaponRecord {
                id: record.id,
                model,
                txd,
                anim_file,
                dist: record.dist,
            };
            // SAFETY: same as ide_obj.
            unsafe { f(&ffi) };
        }
    }

    fn ide_hier(&mut self, record: &crate::records::HierRecord) {
        if let Some(f) = self.cbs.ide_hier {
            let model = self.c_bytes(&record.model);
            let txd = self.c_bytes(&record.txd);
            let ffi = RevcHierRecord {
                id: record.id,
                model,
                txd,
            };
            // SAFETY: same as ide_obj.
            unsafe { f(&ffi) };
        }
    }

    fn ide_car(&mut self, record: &crate::records::VehicleRecord) {
        if let Some(f) = self.cbs.ide_car {
            let model = self.c_bytes(&record.model);
            let txd = self.c_bytes(&record.txd);
            let anim_file = self.c_bytes(&record.anim_file);
            let handling_id = self.c_bytes(&record.handling_id);
            let game_name = self.c_bytes(&record.game_name);
            let kind = match record.kind {
                VehicleKind::Car => vehicle_kind_code::CAR,
                VehicleKind::Boat => vehicle_kind_code::BOAT,
                VehicleKind::Train => vehicle_kind_code::TRAIN,
                VehicleKind::Heli => vehicle_kind_code::HELI,
                VehicleKind::Plane => vehicle_kind_code::PLANE,
                VehicleKind::Bike => vehicle_kind_code::BIKE,
            };
            let class = match record.class {
                VehicleClass::Normal => vehicle_class_code::NORMAL,
                VehicleClass::PoorFamily => vehicle_class_code::POOR_FAMILY,
                VehicleClass::RichFamily => vehicle_class_code::RICH_FAMILY,
                VehicleClass::Executive => vehicle_class_code::EXECUTIVE,
                VehicleClass::Worker => vehicle_class_code::WORKER,
                VehicleClass::Big => vehicle_class_code::BIG,
                VehicleClass::Taxi => vehicle_class_code::TAXI,
                VehicleClass::Moped => vehicle_class_code::MOPED,
                VehicleClass::Motorbike => vehicle_class_code::MOTORBIKE,
                VehicleClass::LeisureBoat => vehicle_class_code::LEISURE_BOAT,
                VehicleClass::WorkerBoat => vehicle_class_code::WORKER_BOAT,
                VehicleClass::Ignore => vehicle_class_code::IGNORE,
                VehicleClass::Other => vehicle_class_code::OTHER,
            };
            let ffi = RevcVehicleRecord {
                id: record.id,
                model,
                txd,
                anim_file,
                handling_id,
                game_name,
                kind,
                vclass: class,
                frequency: record.frequency,
                level: record.level,
                comp_rules: record.comp_rules,
                misc: record.misc,
                wheel_scale: record.wheel_scale,
            };
            // SAFETY: same as ide_obj.
            unsafe { f(&ffi) };
        }
    }

    fn ide_ped(&mut self, record: &crate::records::PedRecord) {
        if let Some(f) = self.cbs.ide_ped {
            let model = self.c_bytes(&record.model);
            let txd = self.c_bytes(&record.txd);
            let ped_type = self.c_bytes(&record.ped_type);
            let ped_stats = self.c_bytes(&record.ped_stats);
            let anim_group = self.c_bytes(&record.anim_group);
            let anim_file = self.c_bytes(&record.anim_file);
            let ffi = RevcPedRecord {
                id: record.id,
                model,
                txd,
                ped_type,
                ped_stats,
                anim_group,
                cars_can_drive: record.cars_can_drive,
                anim_file,
                radio1: record.radio1,
                radio2: record.radio2,
            };
            // SAFETY: same as ide_obj.
            unsafe { f(&ffi) };
        }
    }

    fn ide_path_header(&mut self, record: &crate::records::PathHeaderRecord) {
        if let Some(f) = self.cbs.ide_path_header {
            let kind = match record.kind {
                PathKind::Ped => 0,
                PathKind::Car => 1,
                PathKind::CarOverWater => 2,
            };
            let model = self.c_bytes(&record.model);
            let ffi = RevcPathHeaderRecord {
                kind,
                detached: u8::from(record.detached),
                id: record.id,
                model,
            };
            // SAFETY: same as ide_obj.
            unsafe { f(&ffi) };
        }
    }

    fn ide_path_node(&mut self, record: &crate::records::PathNodeRecord) {
        if let Some(f) = self.cbs.ide_path_node {
            let ffi = RevcPathNodeRecord {
                node: record.node,
                n_type: record.n_type,
                next: record.next,
                cross: record.cross,
                x: record.x,
                y: record.y,
                z: record.z,
                width: record.width,
                num_left: record.num_left,
                num_right: record.num_right,
                speed: record.speed,
                flags: record.flags,
                spawn_rate: record.spawn_rate,
            };
            // SAFETY: same as ide_obj.
            unsafe { f(&ffi) };
        }
    }

    fn ide_2dfx(&mut self, record: &crate::records::TwoDEffectRecord) {
        if let Some(f) = self.cbs.ide_2dfx {
            let mut ffi = Revc2dEffectRecord {
                id: record.id,
                pos: record.pos,
                r: record.r,
                g: record.g,
                b: record.b,
                a: record.a,
                effect_type: record.effect_type,
                kind: fx_kind_code::OTHER,
                corona: b"\0".as_ptr().cast(),
                shadow: b"\0".as_ptr().cast(),
                light_dist: 0.0,
                light_range: 0.0,
                light_size: 0.0,
                light_shadow_size: 0.0,
                light_shadow_intensity: 0,
                light_type: 0,
                light_road_reflection: 0,
                light_flare: 0,
                light_flags: 0,
                particle_type: 0,
                particle_dir: [0.0; 3],
                particle_scale: 0.0,
                attractor_type: 0,
                attractor_dir: [0.0; 3],
                attractor_probability: 0,
                pedattr_type: 0,
                pedattr_queue_dir: [0.0; 3],
                pedattr_use_dir: [0.0; 3],
            };
            match &record.effect {
                EffectData::Light {
                    corona,
                    shadow,
                    dist,
                    range,
                    size,
                    shadow_size,
                    shadow_intensity,
                    light_type,
                    road_reflection,
                    flare,
                    flags,
                } => {
                    ffi.kind = fx_kind_code::LIGHT;
                    ffi.corona = self.c_bytes(corona);
                    ffi.shadow = self.c_bytes(shadow);
                    ffi.light_dist = *dist;
                    ffi.light_range = *range;
                    ffi.light_size = *size;
                    ffi.light_shadow_size = *shadow_size;
                    ffi.light_shadow_intensity = *shadow_intensity;
                    ffi.light_type = *light_type;
                    ffi.light_road_reflection = *road_reflection;
                    ffi.light_flare = *flare;
                    ffi.light_flags = *flags;
                }
                EffectData::Particle {
                    particle_type,
                    dir,
                    scale,
                } => {
                    ffi.kind = fx_kind_code::PARTICLE;
                    ffi.particle_type = *particle_type;
                    ffi.particle_dir = *dir;
                    ffi.particle_scale = *scale;
                }
                EffectData::Attractor {
                    kind,
                    dir,
                    probability,
                } => {
                    ffi.kind = fx_kind_code::ATTRACTOR;
                    ffi.attractor_type = *kind;
                    ffi.attractor_dir = *dir;
                    ffi.attractor_probability = *probability;
                }
                EffectData::PedAttractor {
                    kind,
                    queue_dir,
                    use_dir,
                } => {
                    ffi.kind = fx_kind_code::PED_ATTRACTOR;
                    ffi.pedattr_type = *kind;
                    ffi.pedattr_queue_dir = *queue_dir;
                    ffi.pedattr_use_dir = *use_dir;
                }
                EffectData::Other => {}
            }
            // SAFETY: same as ide_obj.
            unsafe { f(&ffi) };
        }
    }

    fn ide_done(&mut self, min_id: i32, max_id: i32) {
        if let Some(f) = self.cbs.ide_done {
            // SAFETY: plain call by value.
            unsafe { f(min_id, max_id) };
        }
    }

    fn ipl_inst(&mut self, record: &crate::records::InstanceRecord) {
        if let Some(f) = self.cbs.ipl_inst {
            let name = self.c_bytes(&record.name);
            let ffi = RevcInstanceRecord {
                id: record.id,
                name,
                has_area: u8::from(record.has_area),
                area: record.area,
                trans: record.trans,
                scale: record.scale,
                axis: record.axis,
                angle: record.angle,
            };
            // SAFETY: same as ide_obj.
            unsafe { f(&ffi) };
        }
    }

    fn ipl_zone(&mut self, record: &crate::records::ZoneRecord) {
        if let Some(f) = self.cbs.ipl_zone {
            let name = self.c_bytes(&record.name);
            let ffi = RevcZoneRecord {
                name,
                kind: record.kind,
                min: record.min,
                max: record.max,
                level: record.level,
            };
            // SAFETY: same as ide_obj.
            unsafe { f(&ffi) };
        }
    }

    fn ipl_cull(&mut self, record: &crate::records::CullZoneRecord) {
        if let Some(f) = self.cbs.ipl_cull {
            let ffi = RevcCullZoneRecord {
                pos: record.pos,
                min: record.min,
                max: record.max,
                flags: record.flags,
                wanted_level_drop: record.wanted_level_drop,
            };
            // SAFETY: same as ide_obj.
            unsafe { f(&ffi) };
        }
    }

    fn ipl_pick(&mut self, record: &crate::records::PickupRecord) {
        if let Some(f) = self.cbs.ipl_pick {
            let ffi = RevcPickupRecord {
                id: record.id,
                pos: record.pos,
            };
            // SAFETY: same as ide_obj.
            unsafe { f(&ffi) };
        }
    }

    fn ipl_occl(&mut self, record: &crate::records::OcclusionRecord) {
        if let Some(f) = self.cbs.ipl_occl {
            let ffi = RevcOcclusionRecord {
                pos: record.pos,
                width: record.width,
                length: record.length,
                height: record.height,
                angle: record.angle,
            };
            // SAFETY: same as ide_obj.
            unsafe { f(&ffi) };
        }
    }
}

/// `CIniFile::LoadIniFile`'s parse half: reads `gta3.ini` from the game
/// root and writes the clamped ped/car multipliers into `out_ped` /
/// `out_car`. The engine applies its population globals itself.
///
/// # Safety
/// `out_ped`/`out_car` must be null or writable floats; null outputs are
/// simply not written.
#[no_mangle]
pub unsafe extern "C" fn revc_rs_load_ini_file(
    default_ped: f32,
    default_car: f32,
    out_ped: *mut f32,
    out_car: *mut f32,
) {
    let root = ROOT
        .lock()
        .ok()
        .and_then(|guard| guard.clone())
        .unwrap_or_default();
    let mut files = GameRoot::new(root);
    let (ped, car) = crate::inifile::load_ini(&mut files, (default_ped, default_car));
    // SAFETY: caller guarantees writable floats when non-null.
    unsafe {
        if !out_ped.is_null() {
            *out_ped = ped;
        }
        if !out_car.is_null() {
            *out_car = car;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::FileSource;
    use std::collections::BTreeMap;
    use std::sync::Mutex;
    use std::sync::OnceLock;

    /// Shared log of callback hits, so extern "C" fns can record into it.
    static HITS: OnceLock<Mutex<Vec<String>>> = OnceLock::new();

    /// Reads a callback-provided C string into a Rust String.
    fn c_str(ptr: *const c_char) -> String {
        // SAFETY: every pointer the sink hands a callback is arena-backed
        // for the duration of the call.
        unsafe { CStr::from_ptr(ptr) }
            .to_string_lossy()
            .into_owned()
    }

    extern "C" fn hit_log(_level: c_int, message: *const c_char) {
        push(format!("log: {}", c_str(message)));
    }

    extern "C" fn hit_loading_file(path: *const c_char) {
        push(format!("loading: {}", c_str(path)));
    }

    extern "C" fn hit_texdict(name: *const c_char) {
        push(format!("texdict: {}", c_str(name)));
    }

    extern "C" fn hit_first_ipl() {
        push("first_ipl".to_string());
    }

    extern "C" fn hit_ide_obj(record: *const RevcObjRecord) {
        // SAFETY: the record pointer is valid for the call.
        let r = unsafe { &*record };
        push(format!(
            "obj: {} {} {} {} {:?} {} {}",
            r.id,
            c_str(r.model),
            c_str(r.txd),
            r.num_objs,
            r.dist,
            r.flags,
            r.damaged
        ));
    }

    extern "C" fn hit_ipl_inst(record: *const RevcInstanceRecord) {
        // SAFETY: the record pointer is valid for the call.
        let r = unsafe { &*record };
        push(format!(
            "inst: {} {} {:.1}",
            r.id,
            c_str(r.name),
            r.trans[0]
        ));
    }

    extern "C" fn hit_ipl_zone(record: *const RevcZoneRecord) {
        // SAFETY: the record pointer is valid for the call.
        let r = unsafe { &*record };
        push(format!("zone: {} {}", c_str(r.name), r.level));
    }

    fn push(entry: String) {
        HITS.get_or_init(|| Mutex::new(Vec::new()))
            .lock()
            .expect("hits lock poisoned")
            .push(entry);
    }

    fn hits() -> Vec<String> {
        HITS.get_or_init(|| Mutex::new(Vec::new()))
            .lock()
            .expect("hits lock poisoned")
            .clone()
    }

    #[test]
    fn c_callbacks_receive_parsed_records() {
        let dat = b"TEXDICTION MODELS\\GENERIC.TXD\nIDE DATA\\TEST.IDE\nIPL DATA\\MAPS\\BACK.IPL\n"
            .to_vec();
        let ide = b"objs\n100 house01 generic 1 90.0 0\nend\n".to_vec();
        let ipl = b"inst\n300 house01 0 100.0 200.0 10.0 1.0 1.0 1.0 0.0 0.0 1.0 0.5\nend\nzone\ntestzone 0 0 0 0 10 10 10 1\nend\n".to_vec();
        let mut files: BTreeMap<String, Vec<u8>> = BTreeMap::new();
        files.insert("DATA/GTA_VC.DAT".to_string(), dat);
        files.insert("DATA/TEST.IDE".to_string(), ide);
        files.insert("DATA/MAPS/BACK.IPL".to_string(), ipl);

        let cbs = RevcLoaderCallbacks {
            log: Some(hit_log),
            loading_file: Some(hit_loading_file),
            image_path: None,
            texdict: Some(hit_texdict),
            colfile: None,
            modelfile: None,
            hierfile: None,
            splash: None,
            cdimage: None,
            first_ipl: Some(hit_first_ipl),
            ide_obj: Some(hit_ide_obj),
            ide_tobj: None,
            ide_weap: None,
            ide_hier: None,
            ide_car: None,
            ide_ped: None,
            ide_path_header: None,
            ide_path_node: None,
            ide_2dfx: None,
            ide_done: None,
            ipl_inst: Some(hit_ipl_inst),
            ipl_zone: Some(hit_ipl_zone),
            ipl_cull: None,
            ipl_pick: None,
            ipl_occl: None,
        };

        // Drive the same code the C entry point uses, minus the real
        // filesystem: a map-backed FileSource through CbsSink.
        let mut sink = CbsSink::new(&cbs);
        let mut source = MapSource(files);
        let result = datfile::load_level(&mut source, "DATA\\GTA_VC.DAT", &mut sink);
        assert!(result.is_ok(), "{result:?}");

        let log = hits();
        assert!(log.iter().any(|h| h.starts_with("texdict: MODELS")));
        assert!(log.iter().any(|h| h == "first_ipl"));
        assert!(log
            .iter()
            .any(|h| h == "obj: 100 house01 generic 1 [90.0, 0.0, 0.0] 0 0"));
        assert!(log.iter().any(|h| h == "inst: 300 house01 100.0"));
        assert!(log.iter().any(|h| h == "zone: testzone 1"));
    }

    /// A [`FileSource`] over an in-memory map (the blanket impl reads the
    /// map by ref, this one gives the test ownership).
    struct MapSource(BTreeMap<String, Vec<u8>>);

    impl FileSource for MapSource {
        fn read_file(&mut self, path: &str) -> Result<Vec<u8>, LoadError> {
            crate::gamepath::normalize(path);
            let wanted = crate::gamepath::normalize(path);
            for (key, value) in &self.0 {
                if crate::gamepath::normalize(key).eq_ignore_ascii_case(&wanted) {
                    return Ok(value.clone());
                }
            }
            Err(LoadError::FileOpen {
                path: path.to_string(),
            })
        }
    }

    #[test]
    fn err_buffer_is_written_and_terminated() {
        let mut buf = [b'?'; 32];
        // SAFETY: buffer is a valid writable 32-byte array.
        unsafe { write_err(buf.as_mut_ptr().cast(), buf.len(), "failed to open X") };
        assert_eq!(&buf[..16], b"failed to open X");
        assert_eq!(buf[16], 0);
        // A message longer than the buffer is truncated, still NUL-ended.
        let mut small = [b'?'; 5];
        // SAFETY: buffer is a valid writable 5-byte array.
        unsafe { write_err(small.as_mut_ptr().cast(), small.len(), "failed to open X") };
        assert_eq!(&small[..4], b"fail");
        assert_eq!(small[4], 0);
    }
}
