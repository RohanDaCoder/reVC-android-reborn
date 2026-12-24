//! Port of `CFileLoader::LoadScene` (IPL parsing, e.g. `back.ipl`).

use crate::error::{FileSource, LoadError};
use crate::lines;
use crate::records::{
    CullZoneRecord, InstanceRecord, LoaderSink, LogLevel, OcclusionRecord, PathHeaderRecord,
    PathKind, PathNodeRecord, PickupRecord, ZoneRecord,
};
use crate::tokens;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Section {
    None,
    Inst,
    Zone,
    Cull,
    Occl,
    Pick,
    Path,
}

/// Nodes per `PATH` group, matching the original's counter.
const GROUP_NODES: u8 = 12;

/// Loads an IPL file, emitting records to `sink`.
pub fn load_scene(
    files: &mut dyn FileSource,
    path: &[u8],
    sink: &mut dyn LoaderSink,
) -> Result<(), LoadError> {
    let path = String::from_utf8_lossy(path).into_owned();
    sink.log(LogLevel::Debug, &format!("Creating objects from {path}..."));
    let bytes = files.read_file(&path)?;
    let mut section = Section::None;
    let mut group: Option<(u8, i32)> = None;

    for line in lines::lines(&bytes) {
        // Lines arrive left-trimmed, like CFileLoader::LoadLine's result.
        if line.is_empty() || line[0] == b'#' {
            continue;
        }
        if section == Section::None {
            if line.starts_with(b"inst") {
                section = Section::Inst;
            } else if line.starts_with(b"zone") {
                section = Section::Zone;
            } else if line.starts_with(b"cull") {
                section = Section::Cull;
            } else if line.starts_with(b"pick") {
                section = Section::Pick;
            } else if line.starts_with(b"path") {
                section = Section::Path;
            } else if line.starts_with(b"occl") {
                section = Section::Occl;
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
            Section::Inst => match parse_instance(&tokens) {
                Some(record) => sink.ipl_inst(&record),
                None => skip(sink, "INST", &line),
            },
            Section::Zone => match parse_zone(&tokens) {
                Some(record) => sink.ipl_zone(&record),
                None => skip(sink, "ZONE", &line),
            },
            Section::Cull => sink.ipl_cull(&parse_cull_zone(&tokens)),
            Section::Occl => sink.ipl_occl(&parse_occlusion(&tokens)),
            Section::Pick => match parse_pickup(&tokens) {
                Some(record) => sink.ipl_pick(&record),
                None => skip(sink, "PICK", &line),
            },
            Section::Path => {
                if let Some((node, id)) = group {
                    // IPL path groups are always detached: the engine
                    // passes -1 as the id.
                    if let Some(record) = parse_path_node(&tokens, node) {
                        sink.ide_path_node(&record);
                    } else {
                        skip(sink, "PATH node", &line);
                    }
                    if node + 1 == GROUP_NODES {
                        group = None;
                    } else {
                        group = Some((node + 1, id));
                    }
                } else {
                    match parse_path_header(&tokens) {
                        Some((kind, id, model)) => {
                            sink.ide_path_header(&PathHeaderRecord {
                                kind,
                                id,
                                detached: true,
                                model,
                            });
                            group = Some((0, id));
                        }
                        None => skip(sink, "PATH header", &line),
                    }
                }
            }
        }
    }
    sink.log(LogLevel::Debug, "Finished loading IPL");
    Ok(())
}

fn skip(sink: &mut dyn LoaderSink, what: &str, line: &[u8]) {
    sink.log(
        LogLevel::Warn,
        &format!(
            "IPL: skipped {what} line: {}",
            String::from_utf8_lossy(line)
        ),
    );
}

/// `LoadObjectInstance`: thirteen fields with an area, twelve without.
fn parse_instance(tokens: &[&[u8]]) -> Option<InstanceRecord> {
    if tokens.len() < 3 {
        return None;
    }
    let id = tokens::parse_i32(tokens[0])?;
    let name = tokens[1].to_vec();
    let get_f = |i: usize| {
        tokens
            .get(i)
            .and_then(|t| tokens::parse_f32(t))
            .unwrap_or(0.0)
    };
    if tokens.len() >= 13 {
        Some(InstanceRecord {
            id,
            name,
            has_area: true,
            area: get_f(2),
            trans: [get_f(3), get_f(4), get_f(5)],
            scale: [get_f(6), get_f(7), get_f(8)],
            axis: [get_f(9), get_f(10), get_f(11)],
            angle: get_f(12),
        })
    } else if tokens.len() == 12 {
        Some(InstanceRecord {
            id,
            name,
            has_area: false,
            area: 0.0,
            trans: [get_f(2), get_f(3), get_f(4)],
            scale: [get_f(5), get_f(6), get_f(7)],
            axis: [get_f(8), get_f(9), get_f(10)],
            angle: get_f(11),
        })
    } else {
        // The original's two sscanf layouts need 12 or 13 values.
        None
    }
}

/// `LoadZone`: `name type minx miny minz maxx maxy maxz level`.
fn parse_zone(tokens: &[&[u8]]) -> Option<ZoneRecord> {
    if tokens.len() < 9 {
        return None;
    }
    let get_f = |i: usize| tokens::parse_f32(tokens[i]).unwrap_or(0.0);
    Some(ZoneRecord {
        name: tokens[0].to_vec(),
        kind: tokens::parse_i32(tokens[1])?,
        min: [get_f(2), get_f(3), get_f(4)],
        max: [get_f(5), get_f(6), get_f(7)],
        level: tokens::parse_i32(tokens[8]).unwrap_or(0),
    })
}

/// `LoadCullZone`: position, bounds, flags and the (often absent) wanted
/// level drop, which the original defaulted to zero.
fn parse_cull_zone(tokens: &[&[u8]]) -> CullZoneRecord {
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
    CullZoneRecord {
        pos: [get_f(0), get_f(1), get_f(2)],
        min: [get_f(3), get_f(4), get_f(5)],
        max: [get_f(6), get_f(7), get_f(8)],
        flags: get_i(9),
        wanted_level_drop: get_i(10),
    }
}

/// `LoadOcclusionVolume`.
fn parse_occlusion(tokens: &[&[u8]]) -> OcclusionRecord {
    let get_f = |i: usize| {
        tokens
            .get(i)
            .and_then(|t| tokens::parse_f32(t))
            .unwrap_or(0.0)
    };
    OcclusionRecord {
        pos: [get_f(0), get_f(1), get_f(2)],
        width: get_f(3),
        length: get_f(4),
        height: get_f(5),
        angle: get_f(6),
    }
}

/// `LoadPickup` (parsed for parity; the engine discards it).
fn parse_pickup(tokens: &[&[u8]]) -> Option<PickupRecord> {
    if tokens.len() < 4 {
        return None;
    }
    Some(PickupRecord {
        id: tokens::parse_i32(tokens[0])?,
        pos: [
            tokens::parse_f32(tokens[1])?,
            tokens::parse_f32(tokens[2])?,
            tokens::parse_f32(tokens[3])?,
        ],
    })
}

/// Shared `PATH` node layout (see `ide`).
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
        spawn_rate: tokens
            .get(11)
            .and_then(|t| tokens::parse_f32(t))
            .unwrap_or(1.0),
    })
}

/// `LoadPathHeader`: `type id modelname`.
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
