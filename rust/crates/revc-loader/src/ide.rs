//! Port of `CFileLoader::LoadObjectTypes` (IDE parsing).
//!
//! Section keywords are matched the way the original's `isLine4` does: a
//! case-sensitive prefix check on the first bytes of the trimmed line, so
//! the engines' lowercase-only keywords behave exactly as before.
//!
//! Where the original ignored `sscanf`'s match count and used uninitialized
//! stack values, this port skips the line with a `Warn` log; see
//! `rust/PORTING.md` for every such deviation.

use crate::error::{FileSource, LoadError};
use crate::lines;
use crate::records::{
    EffectData, HierRecord, LoaderSink, LogLevel, ObjRecord, PathHeaderRecord, PathKind,
    PathNodeRecord, PedRecord, TimeObjRecord, TwoDEffectRecord, VehicleClass, VehicleKind,
    VehicleRecord, WeaponRecord,
};
use crate::tokens;

/// The `2dFX` node count is part of the format: every effect carries at
/// least the nine base fields.
const FX_BASE_FIELDS: usize = 9;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Section {
    None,
    Objs,
    Tobj,
    Weap,
    Hier,
    Cars,
    Peds,
    Path,
    TwoDfx,
}

/// Loads an IDE file, emitting records (and the final `ide_done`) to `sink`.
pub fn load_object_types(
    files: &mut dyn FileSource,
    path: &[u8],
    sink: &mut dyn LoaderSink,
) -> Result<(), LoadError> {
    let path = String::from_utf8_lossy(path).into_owned();
    sink.log(
        LogLevel::Debug,
        &format!("Loading object types from {path}..."),
    );
    let bytes = files.read_file(&path)?;
    let mut section = Section::None;
    let mut min_id = i32::MAX;
    let mut max_id: i32 = -1;
    let mut group: Option<(PathKind, i32, u8)> = None;

    for line in lines::lines(&bytes) {
        // Lines arrive left-trimmed, like CFileLoader::LoadLine's result.
        if line.is_empty() || line[0] == b'#' {
            continue;
        }
        if section == Section::None {
            if line.starts_with(b"objs") {
                section = Section::Objs;
            } else if line.starts_with(b"tobj") {
                section = Section::Tobj;
            } else if line.starts_with(b"weap") {
                section = Section::Weap;
            } else if line.starts_with(b"hier") {
                section = Section::Hier;
            } else if line.starts_with(b"cars") {
                section = Section::Cars;
            } else if line.starts_with(b"peds") {
                section = Section::Peds;
            } else if line.starts_with(b"path") {
                section = Section::Path;
            } else if line.starts_with(b"2dfx") {
                section = Section::TwoDfx;
            }
            continue;
        }
        if line.starts_with(b"end") {
            section = Section::None;
            continue;
        }
        let tokens = tokens::tokenize(&line);
        match section {
            Section::None => unreachable!("handled above"),
            Section::Objs => {
                // The original updates min/max with the returned id, and
                // LoadObject returns 0 for an unparsable line.
                let id = match parse_obj(&tokens) {
                    Some(record) => {
                        let id = record.id;
                        sink.ide_obj(&record);
                        id
                    }
                    None => 0,
                };
                min_id = min_id.min(id);
                max_id = max_id.max(id);
            }
            Section::Tobj => {
                let id = match parse_time_obj(&tokens) {
                    Some(record) => {
                        let id = record.obj.id;
                        sink.ide_tobj(&record);
                        id
                    }
                    None => 0,
                };
                min_id = min_id.min(id);
                max_id = max_id.max(id);
            }
            Section::Weap => match parse_weapon(&tokens) {
                Some(record) => sink.ide_weap(&record),
                None => skip(sink, "WEAP", &line),
            },
            Section::Hier => match parse_hier(&tokens) {
                Some(record) => sink.ide_hier(&record),
                None => skip(sink, "HIER", &line),
            },
            Section::Cars => match parse_vehicle(&tokens) {
                Some(record) => sink.ide_car(&record),
                None => skip(sink, "CARS", &line),
            },
            Section::Peds => match parse_ped(&tokens) {
                Some(record) => sink.ide_ped(&record),
                None => skip(sink, "PEDS", &line),
            },
            Section::Path => {
                if let Some((kind, id, node)) = group {
                    if let Some(record) = parse_path_node(&tokens, node) {
                        sink.ide_path_node(&record);
                    } else {
                        skip(sink, "PATH node", &line);
                    }
                    if node + 1 == GROUP_NODES {
                        group = None;
                    } else {
                        group = Some((kind, id, node + 1));
                    }
                } else {
                    match parse_path_header(&tokens) {
                        Some((kind, id, model)) => {
                            sink.ide_path_header(&PathHeaderRecord {
                                kind,
                                id,
                                detached: false,
                                model,
                            });
                            group = Some((kind, id, 0));
                        }
                        None => skip(sink, "PATH header", &line),
                    }
                }
            }
            Section::TwoDfx => match parse_2dfx(&tokens, &line) {
                Some(record) => sink.ide_2dfx(&record),
                None => skip(sink, "2dFX", &line),
            },
        }
    }
    sink.ide_done(min_id, max_id);
    Ok(())
}

/// Nodes per `PATH` group; the original resets its counter at twelve.
const GROUP_NODES: u8 = 12;

fn skip(sink: &mut dyn LoaderSink, what: &str, line: &[u8]) {
    sink.log(
        LogLevel::Warn,
        &format!(
            "IDE: skipped {what} line: {}",
            String::from_utf8_lossy(line)
        ),
    );
}

/// `LoadObject`: `id model txd numObjs dist... flags`.
///
/// `numObjs` outside 1..=3 left the original reading uninitialized
/// distances; this port treats it as an unparsable line.
fn parse_obj(tokens: &[&[u8]]) -> Option<ObjRecord> {
    if tokens.len() < 4 {
        return None;
    }
    let id = tokens::parse_i32(tokens[0])?;
    let model = tokens[1].to_vec();
    let txd = tokens[2].to_vec();
    let num_objs = tokens::parse_i32(tokens[3])?;
    if !(1..=3).contains(&num_objs) {
        return None;
    }
    // The original sscanf'd a per-count layout; fields missing from the
    // line stayed uninitialized (zero here, see PORTING.md).
    let mut dist = [0.0f32; 3];
    let mut flags = 0u32;
    let end = 4 + num_objs as usize + 1;
    for (slot, token) in tokens[4..end.min(tokens.len())].iter().enumerate() {
        if slot < num_objs as usize {
            dist[slot] = tokens::parse_f32(token).unwrap_or(0.0);
        } else {
            flags = tokens::parse_hex_u32(token).unwrap_or(0);
        }
    }
    let damaged = match num_objs {
        1 => 0,
        2 => i32::from(dist[0] >= dist[1]),
        _ => {
            if dist[0] >= dist[1] {
                1
            } else if dist[1] >= dist[2] {
                2
            } else {
                0
            }
        }
    };
    Some(ObjRecord {
        id,
        model,
        txd,
        num_objs,
        dist,
        flags,
        damaged,
    })
}

/// `LoadTimeObject`: `LoadObject` plus `timeOn timeOff` after the flags.
fn parse_time_obj(tokens: &[&[u8]]) -> Option<TimeObjRecord> {
    let obj = parse_obj(tokens)?;
    let idx = 4 + obj.num_objs as usize + 1;
    let time_on = tokens
        .get(idx)
        .and_then(|t| tokens::parse_i32(t))
        .unwrap_or(0);
    let time_off = tokens
        .get(idx + 1)
        .and_then(|t| tokens::parse_i32(t))
        .unwrap_or(0);
    Some(TimeObjRecord {
        obj,
        time_on,
        time_off,
    })
}

/// `LoadWeaponObject`: `id model txd animFile numObjs dist` (the original
/// ignores the parsed `numObjs` and stores one atomic).
fn parse_weapon(tokens: &[&[u8]]) -> Option<WeaponRecord> {
    if tokens.len() < 6 {
        return None;
    }
    Some(WeaponRecord {
        id: tokens::parse_i32(tokens[0])?,
        model: tokens[1].to_vec(),
        txd: tokens[2].to_vec(),
        anim_file: tokens[3].to_vec(),
        dist: tokens::parse_f32(tokens[5]).unwrap_or(0.0),
    })
}

/// `LoadClumpObject`: `id model txd`.
fn parse_hier(tokens: &[&[u8]]) -> Option<HierRecord> {
    if tokens.len() < 3 {
        return None;
    }
    Some(HierRecord {
        id: tokens::parse_i32(tokens[0])?,
        model: tokens[1].to_vec(),
        txd: tokens[2].to_vec(),
    })
}

/// `LoadVehicleObject`: `id model txd type handlingId gamename animFile
/// vehclass frequency level comprules misc wheelScale`.
///
/// An unknown `type` hit `assert(0)` (release builds: an unset vehicle
/// type); this port skips the line instead.
///
/// Only eleven fields are required: stock Vice City `default.ide` writes
/// boats and helicopters with eleven tokens and planes with twelve
/// (no `misc`/`wheelScale` tail), and the original's partial `sscanf`
/// accepted those lines. Requiring all thirteen skipped every
/// boat/plane/heli model, which then crashed `LoadVehicleColours` on a
/// nil modelinfo. Missing tail fields default to zero (the original
/// used stale stack values; boats/helis ignore both fields anyway).
fn parse_vehicle(tokens: &[&[u8]]) -> Option<VehicleRecord> {
    if tokens.len() < 11 {
        return None;
    }
    let kind = match tokens[3] {
        b"car" => VehicleKind::Car,
        b"boat" => VehicleKind::Boat,
        b"train" => VehicleKind::Train,
        b"heli" => VehicleKind::Heli,
        b"plane" => VehicleKind::Plane,
        b"bike" => VehicleKind::Bike,
        _ => return None,
    };
    let class = match tokens[7] {
        b"normal" => VehicleClass::Normal,
        b"poorfamily" => VehicleClass::PoorFamily,
        b"richfamily" => VehicleClass::RichFamily,
        b"executive" => VehicleClass::Executive,
        b"worker" => VehicleClass::Worker,
        b"big" => VehicleClass::Big,
        b"taxi" => VehicleClass::Taxi,
        b"moped" => VehicleClass::Moped,
        b"motorbike" => VehicleClass::Motorbike,
        b"leisureboat" => VehicleClass::LeisureBoat,
        b"workerboat" => VehicleClass::WorkerBoat,
        b"ignore" => VehicleClass::Ignore,
        _ => VehicleClass::Other,
    };
    Some(VehicleRecord {
        id: tokens::parse_i32(tokens[0])?,
        model: tokens[1].to_vec(),
        txd: tokens[2].to_vec(),
        kind,
        handling_id: tokens[4].to_vec(),
        game_name: replace_underscores(tokens[5]),
        anim_file: tokens[6].to_vec(),
        class,
        frequency: tokens::parse_i32(tokens[8]).unwrap_or(0) as u32,
        level: tokens::parse_i32(tokens[9]).unwrap_or(0),
        comp_rules: tokens::parse_hex_u32(tokens[10]).unwrap_or(0),
        misc: tokens
            .get(11)
            .and_then(|t| tokens::parse_i32(t))
            .unwrap_or(0),
        wheel_scale: tokens
            .get(12)
            .and_then(|t| tokens::parse_f32(t))
            .unwrap_or(0.0),
    })
}

/// The original rewrote `_` to spaces inside the vehicle game name.
fn replace_underscores(token: &[u8]) -> Vec<u8> {
    token
        .iter()
        .map(|&b| if b == b'_' { b' ' } else { b })
        .collect()
}

/// `LoadPedObject`: `id model txd pedType pedStats animGroup carsCanDrive
/// animFile radio1 radio2` with `carsCanDrive` read as hex.
fn parse_ped(tokens: &[&[u8]]) -> Option<PedRecord> {
    if tokens.len() < 10 {
        return None;
    }
    Some(PedRecord {
        id: tokens::parse_i32(tokens[0])?,
        model: tokens[1].to_vec(),
        txd: tokens[2].to_vec(),
        ped_type: tokens[3].to_vec(),
        ped_stats: tokens[4].to_vec(),
        anim_group: tokens[5].to_vec(),
        cars_can_drive: tokens::parse_hex_u32(tokens[6]).unwrap_or(0) as i32,
        anim_file: tokens[7].to_vec(),
        radio1: tokens::parse_i32(tokens[8]).unwrap_or(0),
        radio2: tokens::parse_i32(tokens[9]).unwrap_or(0),
    })
}

/// `LoadPathHeader`: `type id modelname` (note the type comes first).
fn parse_path_header(tokens: &[&[u8]]) -> Option<(PathKind, i32, Vec<u8>)> {
    if tokens.len() < 3 {
        return None;
    }
    let kind = match tokens::parse_i32(tokens[0])? {
        0 => PathKind::Ped,
        1 => PathKind::Car,
        2 => PathKind::CarOverWater,
        _ => return None,
    };
    Some((kind, tokens::parse_i32(tokens[1])?, tokens[2].to_vec()))
}

/// A `PATH` node line, shared by the ped and car layouts. A line the
/// original could not fully parse kept its other fields uninitialized while
/// still storing the node; those become zero here.
fn parse_path_node(tokens: &[&[u8]], node: u8) -> Option<PathNodeRecord> {
    if tokens.len() < 3 {
        return None;
    }
    let n_type = tokens::parse_i32(tokens[0])?;
    let next = tokens::parse_i32(tokens[1])?;
    let cross = tokens::parse_i32(tokens[2])?;
    let get_f = |i: usize| {
        tokens
            .get(i)
            .and_then(|t| tokens::parse_f32(t))
            .unwrap_or(0.0)
    };
    let get_i = |i: usize| {
        tokens
            .get(i)
            .and_then(|t| tokens::parse_i32(t))
            .unwrap_or(0)
    };
    Some(PathNodeRecord {
        node,
        n_type,
        next,
        cross,
        x: get_f(3),
        y: get_f(4),
        z: get_f(5),
        width: get_f(6),
        num_left: get_i(7),
        num_right: get_i(8),
        speed: get_i(9),
        flags: get_i(10),
        // The original defaulted the spawn rate to 1.0 when the line did
        // not carry all twelve fields.
        spawn_rate: tokens
            .get(11)
            .and_then(|t| tokens::parse_f32(t))
            .unwrap_or(1.0),
    })
}

/// `Load2dEffect`: the nine base fields, then a per-type tail.
fn parse_2dfx(tokens: &[&[u8]], line: &[u8]) -> Option<TwoDEffectRecord> {
    if tokens.len() < FX_BASE_FIELDS {
        return None;
    }
    let id = tokens::parse_i32(tokens[0])?;
    let get_f = |i: usize| tokens::parse_f32(tokens[i]).unwrap_or(0.0);
    let get_i = |i: usize| tokens::parse_i32(tokens[i]).unwrap_or(0);
    // The engine stores the type in a byte and switches on that; keep the
    // truncation so the dispatch matches the original.
    let effect_type = get_i(8) as u8;
    let effect = match effect_type {
        0 => {
            // The original scanned the raw line for the two quoted texture
            // names; unterminated quotes walked it off the buffer.
            let corona = tokens::quoted(line, 0)?;
            let shadow = tokens::quoted(line, 1)?;
            let tail = tokens::tokenize(tokens::after_quoted(line, 1));
            let get_tf = |i: usize| {
                tail.get(i)
                    .and_then(|t| tokens::parse_f32(t))
                    .unwrap_or(0.0)
            };
            let get_ti = |i: usize| tail.get(i).and_then(|t| tokens::parse_i32(t)).unwrap_or(0);
            EffectData::Light {
                corona: corona.to_vec(),
                shadow: shadow.to_vec(),
                dist: get_tf(0),
                range: get_tf(1),
                size: get_tf(2),
                shadow_size: get_tf(3),
                shadow_intensity: get_ti(4),
                light_type: get_ti(5),
                road_reflection: get_ti(6),
                flare: get_ti(7),
                flags: get_ti(8),
            }
        }
        1 => EffectData::Particle {
            particle_type: get_i(9),
            dir: [get_f(10), get_f(11), get_f(12)],
            scale: get_f(13),
        },
        2 => EffectData::Attractor {
            kind: get_i(9),
            dir: [get_f(10), get_f(11), get_f(12)],
            probability: get_i(13),
        },
        3 => EffectData::PedAttractor {
            kind: get_i(9),
            queue_dir: [get_f(10), get_f(11), get_f(12)],
            use_dir: [get_f(13), get_f(14), get_f(15)],
        },
        _ => EffectData::Other,
    };
    Some(TwoDEffectRecord {
        id,
        pos: [get_f(1), get_f(2), get_f(3)],
        r: get_i(4),
        g: get_i(5),
        b: get_i(6),
        a: get_i(7),
        effect_type,
        effect,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn toks(line: &str) -> Vec<&[u8]> {
        line.split_whitespace().map(str::as_bytes).collect()
    }

    #[test]
    fn vehicle_short_lines_default_the_tail_fields() {
        // Stock default.ide: boats/helicopters carry eleven tokens,
        // planes twelve; the tail fields default to zero.
        let boat = parse_vehicle(&toks("136 rio rio boat RIO RIO null leisureboat 10 7 0"))
            .expect("eleven-token boat line parses");
        assert!(matches!(boat.kind, VehicleKind::Boat));
        assert_eq!(boat.misc, 0);
        assert_eq!(boat.wheel_scale, 0.0);

        let plane = parse_vehicle(&toks(
            "180 airtrain airtrain plane AIRTRAIN AEROPL null ignore 10 7 0 257",
        ))
        .expect("twelve-token plane line parses");
        assert!(matches!(plane.kind, VehicleKind::Plane));
        assert_eq!(plane.misc, 257);
    }
}
