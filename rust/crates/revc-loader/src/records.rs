//! Typed records the parsers produce, and the [`LoaderSink`] the engine
//! implements to consume them.
//!
//! Engine-side work (creating model infos, buildings, zones, path nodes)
//! stays in C++; a record is exactly the set of values the original
//! extracted with `sscanf` before calling into the engine.
//!
//! Names are raw bytes (`Vec<u8>`) because GTA data files are not
//! guaranteed to be valid UTF-8; `LoadLine` normalization already turned
//! control bytes into spaces, so a name never contains a NUL.

/// Log severity for [`LoaderSink::log`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LogLevel {
    /// Verbose detail; the engine's `debug()` channel.
    Debug,
    /// Normal progress information.
    Info,
    /// A line was skipped or a value clamped; the game still loads.
    Warn,
    /// Something failed.
    Error,
}

/// A model line from `OBJS` (after `CFileLoader::LoadObject`'s sscanf).
#[derive(Debug, Clone, PartialEq)]
pub struct ObjRecord {
    pub id: i32,
    pub model: Vec<u8>,
    pub txd: Vec<u8>,
    pub num_objs: i32,
    pub dist: [f32; 3],
    pub flags: u32,
    pub damaged: i32,
}

/// A model line from `TOBJ` (`LoadTimeObject`).
#[derive(Debug, Clone, PartialEq)]
pub struct TimeObjRecord {
    pub obj: ObjRecord,
    pub time_on: i32,
    pub time_off: i32,
}

/// A weapon line from `WEAP` (`LoadWeaponObject`).
#[derive(Debug, Clone, PartialEq)]
pub struct WeaponRecord {
    pub id: i32,
    pub model: Vec<u8>,
    pub txd: Vec<u8>,
    pub anim_file: Vec<u8>,
    pub dist: f32,
}

/// A clump line from `HIER` (`LoadClumpObject`).
#[derive(Debug, Clone, PartialEq)]
pub struct HierRecord {
    pub id: i32,
    pub model: Vec<u8>,
    pub txd: Vec<u8>,
}

/// Vehicle body kinds from `CARS`; the engine's `VEHICLE_TYPE_*`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VehicleKind {
    Car,
    Boat,
    Train,
    Heli,
    Plane,
    Bike,
}

/// Vehicle traffic classes from `CARS`; the engine's `CCarCtrl` classes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VehicleClass {
    Normal,
    PoorFamily,
    RichFamily,
    Executive,
    Worker,
    Big,
    Taxi,
    Moped,
    Motorbike,
    LeisureBoat,
    WorkerBoat,
    /// `ignore`: the engine sets the class to -1 and skips the car array.
    Ignore,
    /// Anything else: the original fell through its strcmp chain leaving
    /// the engine-default class in place.
    Other,
}

/// A vehicle line from `CARS` (`LoadVehicleObject`).
#[derive(Debug, Clone, PartialEq)]
pub struct VehicleRecord {
    pub id: i32,
    pub model: Vec<u8>,
    pub txd: Vec<u8>,
    pub kind: VehicleKind,
    pub handling_id: Vec<u8>,
    /// Game display name with underscores already turned into spaces.
    pub game_name: Vec<u8>,
    pub anim_file: Vec<u8>,
    pub class: VehicleClass,
    pub frequency: u32,
    pub level: i32,
    pub comp_rules: u32,
    pub misc: i32,
    pub wheel_scale: f32,
}

/// A ped line from `PEDS` (`LoadPedObject`).
#[derive(Debug, Clone, PartialEq)]
pub struct PedRecord {
    pub id: i32,
    pub model: Vec<u8>,
    pub txd: Vec<u8>,
    pub ped_type: Vec<u8>,
    pub ped_stats: Vec<u8>,
    pub anim_group: Vec<u8>,
    /// Parsed as hex, like the original's `%x`.
    pub cars_can_drive: i32,
    pub anim_file: Vec<u8>,
    pub radio1: i32,
    pub radio2: i32,
}

/// Path group types (`PATH` headers).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PathKind {
    Ped,
    Car,
    CarOverWater,
}

/// A `PATH` group header (`LoadPathHeader`).
#[derive(Debug, Clone, PartialEq)]
pub struct PathHeaderRecord {
    pub kind: PathKind,
    /// Model id from the header (IDE paths); IPL paths are detached and
    /// the engine passes -1 for their nodes instead.
    pub id: i32,
    /// `true` for the detached groups an IPL carries.
    pub detached: bool,
    pub model: Vec<u8>,
}

/// One of the twelve nodes of a `PATH` group.
#[derive(Debug, Clone, PartialEq)]
pub struct PathNodeRecord {
    /// Node index inside its group, 0..12.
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

/// The type-specific part of a `2dFX` line.
#[derive(Debug, Clone, PartialEq)]
pub enum EffectData {
    /// `EFFECT_LIGHT` (0): two quoted texture names plus nine values.
    Light {
        corona: Vec<u8>,
        shadow: Vec<u8>,
        dist: f32,
        range: f32,
        size: f32,
        shadow_size: f32,
        shadow_intensity: i32,
        light_type: i32,
        road_reflection: i32,
        flare: i32,
        flags: i32,
    },
    /// `EFFECT_PARTICLE` (1).
    Particle {
        particle_type: i32,
        dir: [f32; 3],
        scale: f32,
    },
    /// `EFFECT_ATTRACTOR` (2).
    Attractor {
        kind: i32,
        dir: [f32; 3],
        probability: i32,
    },
    /// `EFFECT_PED_ATTRACTOR` (3).
    PedAttractor {
        kind: i32,
        queue_dir: [f32; 3],
        use_dir: [f32; 3],
    },
    /// Any other type (`EFFECT_SUNGLARE` and beyond): the original created
    /// the effect with the base fields only.
    Other,
}

/// A `2dFX` line (`Load2dEffect`).
#[derive(Debug, Clone, PartialEq)]
pub struct TwoDEffectRecord {
    pub id: i32,
    pub pos: [f32; 3],
    pub r: i32,
    pub g: i32,
    pub b: i32,
    pub a: i32,
    /// Truncated to a byte like the engine's `C2dEffect::type`.
    pub effect_type: u8,
    pub effect: EffectData,
}

/// An `INST` line (`LoadObjectInstance`).
#[derive(Debug, Clone, PartialEq)]
pub struct InstanceRecord {
    pub id: i32,
    pub name: Vec<u8>,
    pub has_area: bool,
    pub area: f32,
    pub trans: [f32; 3],
    pub scale: [f32; 3],
    pub axis: [f32; 3],
    pub angle: f32,
}

/// A `ZONE` line (`LoadZone`).
#[derive(Debug, Clone, PartialEq)]
pub struct ZoneRecord {
    pub name: Vec<u8>,
    pub kind: i32,
    pub min: [f32; 3],
    pub max: [f32; 3],
    pub level: i32,
}

/// A `CULL` line (`LoadCullZone`).
#[derive(Debug, Clone, PartialEq)]
pub struct CullZoneRecord {
    pub pos: [f32; 3],
    pub min: [f32; 3],
    pub max: [f32; 3],
    pub flags: i32,
    pub wanted_level_drop: i32,
}

/// A `PICK` line (`LoadPickup`; the original parsed and discarded it).
#[derive(Debug, Clone, PartialEq)]
pub struct PickupRecord {
    pub id: i32,
    pub pos: [f32; 3],
}

/// An `OCCL` line (`LoadOcclusionVolume`).
#[derive(Debug, Clone, PartialEq)]
pub struct OcclusionRecord {
    pub pos: [f32; 3],
    pub width: f32,
    pub length: f32,
    pub height: f32,
    pub angle: f32,
}

/// Receives the parsed content of the game's data files.
///
/// Every method has a default no-op implementation, mirroring the original
/// where a missing callback simply does nothing. The C++ engine implements
/// this trait over its C callbacks (see `ffi.rs` and
/// `src/core/RustLoader.cpp`).
///
/// Paths and names are raw bytes because the data files are not guaranteed
/// to be valid UTF-8; after `LoadLine` normalization they never contain a
/// NUL, so they map straight onto C strings.
pub trait LoaderSink {
    /// Progress/diagnostic logging (level + message).
    fn log(&mut self, _level: LogLevel, _message: &str) {}

    /// The engine shows "<file>" on the loading overlay (the original's
    /// `LoadingScreenLoadingFile`).
    fn loading_file(&mut self, _path: &[u8]) {}
    /// `IMAGEPATH` directive.
    fn image_path(&mut self, _path: &[u8]) {}
    /// `TEXDICTION` directive.
    fn texdict(&mut self, _name: &[u8]) {}
    /// `COLFILE` directive (the slot in the line is unused by the engine).
    fn colfile(&mut self, _path: &[u8]) {}
    /// `MODELFILE` directive.
    fn modelfile(&mut self, _path: &[u8]) {}
    /// `HIERFILE` directive.
    fn hierfile(&mut self, _path: &[u8]) {}
    /// `SPLASH` directive.
    fn splash(&mut self) {}
    /// `CDIMAGE` directive.
    fn cdimage(&mut self, _path: &[u8]) {}
    /// Runs once before the first `IPL`: object data, streaming and
    /// collision initialization (the original's `objectsLoaded` block).
    fn first_ipl(&mut self) {}

    /// An `OBJS` line.
    fn ide_obj(&mut self, _record: &ObjRecord) {}
    /// A `TOBJ` line.
    fn ide_tobj(&mut self, _record: &TimeObjRecord) {}
    /// A `WEAP` line.
    fn ide_weap(&mut self, _record: &WeaponRecord) {}
    /// A `HIER` line.
    fn ide_hier(&mut self, _record: &HierRecord) {}
    /// A `CARS` line.
    fn ide_car(&mut self, _record: &VehicleRecord) {}
    /// A `PEDS` line.
    fn ide_ped(&mut self, _record: &PedRecord) {}
    /// The header of a `PATH` group (12 nodes follow).
    fn ide_path_header(&mut self, _record: &PathHeaderRecord) {}
    /// One node of a `PATH` group.
    fn ide_path_node(&mut self, _record: &PathNodeRecord) {}
    /// A `2dFX` line.
    fn ide_2dfx(&mut self, _record: &TwoDEffectRecord) {}
    /// End of an IDE file; the engine's big-building setup gets
    /// `min_id`/`max_id` (which include the original's quirky 0 for
    /// unparsable OBJS/TOBJ lines).
    fn ide_done(&mut self, _min_id: i32, _max_id: i32) {}

    /// An `INST` line.
    fn ipl_inst(&mut self, _record: &InstanceRecord) {}
    /// A `ZONE` line.
    fn ipl_zone(&mut self, _record: &ZoneRecord) {}
    /// A `CULL` line.
    fn ipl_cull(&mut self, _record: &CullZoneRecord) {}
    /// A `PICK` line (parsed for parity; the engine discards it).
    fn ipl_pick(&mut self, _record: &PickupRecord) {}
    /// An `OCCL` line.
    fn ipl_occl(&mut self, _record: &OcclusionRecord) {}
}
