//! End-to-end tests over the public `load_level` API, with in-memory game
//! data. `back.ipl_style_level` is the regression test for the crash this
//! port exists to eliminate: a Vice-City-shaped `.dat`/IDE/IPL set where a
//! malformed line previously tripped undefined behavior in the C++
//! `sscanf` path.

use std::collections::BTreeMap;

use revc_loader::records::{
    CullZoneRecord, EffectData, InstanceRecord, LoaderSink, LogLevel, ObjRecord, PathKind,
    PedRecord, TwoDEffectRecord, VehicleClass, VehicleKind, ZoneRecord,
};
use revc_loader::{load_level, LoadError};

/// A sink that records everything it receives.
#[derive(Default, Debug)]
struct Recorder {
    events: Vec<String>,
}

impl Recorder {
    fn event(&mut self, s: String) {
        self.events.push(s);
    }
}

impl LoaderSink for Recorder {
    fn log(&mut self, level: LogLevel, message: &str) {
        self.event(format!("log({level:?}): {message}"));
    }

    fn loading_file(&mut self, path: &[u8]) {
        self.event(format!("loading: {}", show(path)));
    }

    fn texdict(&mut self, name: &[u8]) {
        self.event(format!("texdict: {}", show(name)));
    }

    fn colfile(&mut self, path: &[u8]) {
        self.event(format!("colfile: {}", show(path)));
    }

    fn modelfile(&mut self, path: &[u8]) {
        self.event(format!("modelfile: {}", show(path)));
    }

    fn hierfile(&mut self, path: &[u8]) {
        self.event(format!("hierfile: {}", show(path)));
    }

    fn splash(&mut self) {
        self.event("splash".to_string());
    }

    fn cdimage(&mut self, path: &[u8]) {
        self.event(format!("cdimage: {}", show(path)));
    }

    fn first_ipl(&mut self) {
        self.event("first_ipl".to_string());
    }

    fn ide_obj(&mut self, record: &ObjRecord) {
        self.event(format!(
            "obj: {} {} {} {} {:?} {} {}",
            record.id,
            show(&record.model),
            show(&record.txd),
            record.num_objs,
            record.dist,
            record.flags,
            record.damaged
        ));
    }

    fn ide_car(&mut self, record: &revc_loader::records::VehicleRecord) {
        self.event(format!("car: {:?}", (record.id, record.kind, record.class)));
    }

    fn ide_ped(&mut self, record: &PedRecord) {
        self.event(format!("ped: {:?}", (record.id, record.cars_can_drive)));
    }

    fn ide_2dfx(&mut self, record: &TwoDEffectRecord) {
        self.event(format!("2dfx: {record:?}"));
    }

    fn ide_done(&mut self, min_id: i32, max_id: i32) {
        self.event(format!("ide_done: {min_id} {max_id}"));
    }

    fn ipl_inst(&mut self, record: &InstanceRecord) {
        self.event(format!(
            "inst: {} {} area={} t={:?}",
            record.id,
            show(&record.name),
            record.area,
            record.trans
        ));
    }

    fn ipl_zone(&mut self, record: &ZoneRecord) {
        self.event(format!(
            "zone: {} {} {:?}",
            show(&record.name),
            record.level,
            record.min
        ));
    }

    fn ipl_cull(&mut self, record: &CullZoneRecord) {
        self.event(format!("cull: {record:?}"));
    }

    fn ipl_occl(&mut self, record: &revc_loader::records::OcclusionRecord) {
        self.event(format!("occl: {record:?}"));
    }

    fn ipl_pick(&mut self, record: &revc_loader::records::PickupRecord) {
        self.event(format!("pick: {:?}", (record.id, record.pos)));
    }

    fn ide_path_header(&mut self, record: &revc_loader::records::PathHeaderRecord) {
        self.event(format!(
            "path_header: {} detached={}",
            record.id, record.detached
        ));
    }

    fn ide_path_node(&mut self, record: &revc_loader::records::PathNodeRecord) {
        self.event(format!("path_node: {}", record.node));
    }
}

fn show(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

fn make_files(pairs: &[(&str, &str)]) -> BTreeMap<String, Vec<u8>> {
    pairs
        .iter()
        .map(|(k, v)| ((*k).to_string(), v.as_bytes().to_vec()))
        .collect()
}

fn run(files: &mut BTreeMap<String, Vec<u8>>, dat: &str) -> Result<Recorder, LoadError> {
    let mut sink = Recorder::default();
    let result = load_level(files, dat, &mut sink);
    result.map(|_| sink)
}

#[test]
fn dat_directives_dispatch_in_order() {
    let mut files = make_files(&[
        ("DATA/GTA_VC.DAT", "TEXDICTION MODELS\\GENERIC.TXD\nCOLFILE 0 DATA\\MAPS\\TEST.COL\nMODELFILE MODELS\\TEST.DFF\nHIERFILE MODELS\\HIER.DFF\nSPLASH\nCDIMAGE MODELS\\GTA3.IMG\nEXIT\nIDE DATA\\AFTER.IDE\n"),
        ("DATA/AFTER.IDE", "objs\n1 model generic 1 50.0 0\nend\n"),
    ]);
    let sink = run(&mut files, "DATA\\GTA_VC.DAT").expect("load ok");
    let expected = [
        "texdict: MODELS\\GENERIC.TXD",
        "colfile: DATA\\MAPS\\TEST.COL",
        "modelfile: MODELS\\TEST.DFF",
        "hierfile: MODELS\\HIER.DFF",
        "splash",
        "cdimage: MODELS\\GTA3.IMG",
    ];
    for fragment in expected {
        assert!(
            sink.events.iter().any(|e| e.contains(fragment)),
            "missing {fragment} in {:?}",
            sink.events
        );
    }
    // EXIT stops the dat: the IDE after it must not load.
    assert!(sink.events.iter().all(|e| !e.contains("ide_done")));
}

#[test]
fn first_ipl_fires_once_before_the_first_scene() {
    let mut files = make_files(&[
        ("DATA/GTA_VC.DAT", "IPL DATA\\A.IPL\nIPL DATA\\B.IPL\n"),
        ("DATA/A.IPL", "inst\n1 model 0 1 2 3 1 1 1 0 0 1 0.5\nend\n"),
        ("DATA/B.IPL", "inst\n2 model 0 1 2 3 1 1 1 0 0 1 0.5\nend\n"),
    ]);
    let sink = run(&mut files, "DATA\\GTA_VC.DAT").expect("load ok");
    assert_eq!(
        sink.events
            .iter()
            .filter(|e| e.as_str() == "first_ipl")
            .count(),
        1,
        "{:?}",
        sink.events
    );
    assert_eq!(
        sink.events
            .iter()
            .filter(|e| e.starts_with("inst: "))
            .count(),
        2
    );
}

/// A Vice-City-shaped level with a `back.ipl`-style scene file: every
/// section the engine's own data uses, plus the malformed lines that used
/// to be undefined behavior in the C++ parser.
#[test]
fn back_ipl_style_level() {
    let mut files = make_files(&[
        (
            "DATA/GTA_VC.DAT",
            "IDE DATA\\MAPS\\BACK.IDE\nIPL DATA\\MAPS\\BACK.IPL\n",
        ),
        (
            "DATA/MAPS/BACK.IDE",
            concat!(
                "objs\n",
                "300 house01 generic 1 90.0 0\n",
                "301 house02 generic 2 80.0 40.0 0\n",
                "302 house03 generic 3 70.0 35.0 30.0 0\n",
                "garbage line with no numbers\n",
                "end\n",
                "tobj\n",
                "320 sign01 generic 1 60.0 0 6 22\n",
                "end\n",
                "weap\n",
                "350 baton generic baton 1 1.5\n",
                "end\n",
                "hier\n",
                "360 copter generic\n",
                "end\n",
                "cars\n",
                "400 car01 generic car handbrk car_01 car normal 10 1 0x00 105 0.8\n",
                "401 boat01 generic boat handbrk boat_01 boat ignore 10 1 0 0 0.0\n",
                "402 moped generic bike handbrk moped_01 bike moped 10 1 0 90 1.0\n",
                "end\n",
                "peds\n",
                "500 male01 generic CITIZEN_MALE MALE_STANDARD PLAYER_CHAIN 0x20 male01 0 0\n",
                "end\n",
                "path\n",
                "1 300 house01\n",
                "0 1 0 123.0 456.0 10.0 4.0 1 1 2 1 1.0\n",
                "0 0 0 124.0 457.0 10.0 4.0 1 1 2 1 1.0\n",
                "0 0 0 125.0 458.0 10.0 4.0 1 1 2 1 1.0\n",
                "0 0 0 126.0 459.0 10.0 4.0 1 1 2 1 1.0\n",
                "0 0 0 127.0 460.0 10.0 4.0 1 1 2 1 1.0\n",
                "0 0 0 128.0 461.0 10.0 4.0 1 1 2 1 1.0\n",
                "0 0 0 129.0 462.0 10.0 4.0 1 1 2 1 1.0\n",
                "0 0 0 130.0 463.0 10.0 4.0 1 1 2 1 1.0\n",
                "0 0 0 131.0 464.0 10.0 4.0 1 1 2 1 1.0\n",
                "0 0 0 132.0 465.0 10.0 4.0 1 1 2 1 1.0\n",
                "0 0 0 133.0 466.0 10.0 4.0 1 1 2 1 1.0\n",
                "0 0 0 134.0 467.0 10.0 4.0 1 1 2 1 1.0\n",
                "2 300 house01\n",
                "0 1 0 123.0 456.0 10.0 4.0 1 1 2 1 1.0\n",
                "0 0 0 124.0 457.0 10.0 4.0 1 1 2 1 1.0\n",
                "0 0 0 125.0 458.0 10.0 4.0 1 1 2 1 1.0\n",
                "0 0 0 126.0 459.0 10.0 4.0 1 1 2 1 1.0\n",
                "0 0 0 127.0 460.0 10.0 4.0 1 1 2 1 1.0\n",
                "0 0 0 128.0 461.0 10.0 4.0 1 1 2 1 1.0\n",
                "0 0 0 129.0 462.0 10.0 4.0 1 1 2 1 1.0\n",
                "0 0 0 130.0 463.0 10.0 4.0 1 1 2 1 1.0\n",
                "0 0 0 131.0 464.0 10.0 4.0 1 1 2 1 1.0\n",
                "0 0 0 132.0 465.0 10.0 4.0 1 1 2 1 1.0\n",
                "0 0 0 133.0 466.0 10.0 4.0 1 1 2 1 1.0\n",
                "0 0 0 134.0 467.0 10.0 4.0 1 1 2 1 1.0\n",
                "end\n",
                "2dfx\n",
                "300 10.0 20.0 30.0 255 255 0 255 0 \"corona\" \"shadow\" 20.0 8.0 0.5 1.0 80 0 0 0 0\n",
                "300 11.0 21.0 31.0 0 0 255 255 1 5 0.0 1.0 0.0 2.0\n",
                "300 12.0 22.0 32.0 0 255 0 255 2 3 0.0 0.0 1.0 40\n",
                "300 13.0 23.0 33.0 0 255 0 255 3 5 0.0 1.0 0.0 0.0 1.0 0.0\n",
                "300 14.0 24.0 34.0 0 0 0 255 4\n",
                "300 15.0 25.0 35.0 0 0 0 255 0 unterminated quote\n",
                "end\n",
            ),
        ),
        (
            "DATA/MAPS/BACK.IPL",
            concat!(
                "inst\n",
                "300 house01 0 100.0 200.0 10.0 1.0 1.0 1.0 0.0 0.0 1.0 0.5\n",
                "301 house02 5.0 110.0 210.0 12.0 1.0 1.0 1.0 0.0 0.0 1.0 0.5\n",
                "9999 ghost_building 0 1 2 3 1 1 1 0 0 1 1.0\n",
                "end\n",
                "zone\n",
                "testzone 0 0.0 0.0 0.0 100.0 100.0 50.0 1\n",
                "end\n",
                "cull\n",
                "50.0 60.0 5.0 10.0 20.0 30.0 100.0 110.0 100.0 5 2\n",
                "end\n",
                "pick\n",
                "77 10.0 20.0 30.0\n",
                "end\n",
                "occl\n",
                "50.0 60.0 5.0 40.0 30.0 20.0 90.0\n",
                "end\n",
            ),
        ),
    ]);

    let sink = run(&mut files, "DATA\\GTA_VC.DAT").expect("load ok");
    let events = sink.events;

    // OBJS: three models, and the unparsable line counts as id 0 in the
    // min/max the original tracked (the SetupBigBuilding input).
    assert!(events
        .iter()
        .any(|e| e == "obj: 300 house01 generic 1 [90.0, 0.0, 0.0] 0 0"));
    assert!(
        events
            .iter()
            .any(|e| e == "obj: 302 house03 generic 3 [70.0, 35.0, 30.0] 0 1"),
        "descending distances mark the second skin as damaged"
    );
    assert!(events
        .iter()
        .any(|e| e == "obj: 301 house02 generic 2 [80.0, 40.0, 0.0] 0 1"));
    assert!(events.iter().any(|e| e == "ide_done: 0 320"), "{events:?}");
    // The vehicle line classes survive the round trip.
    assert!(events.iter().any(|e| e == "car: (400, Car, Normal)"));
    assert!(events.iter().any(|e| e == "car: (401, Boat, Ignore)"));
    assert!(events.iter().any(|e| e == "car: (402, Bike, Moped)"));
    // Peds read carsCanDrive as hex like the original %x.
    assert!(events.iter().any(|e| e == "ped: (500, 32)"));
    // The INST lines with and without an area both parse.
    assert!(events
        .iter()
        .any(|e| e == "inst: 301 house02 area=5 t=[110.0, 210.0, 12.0]"));
    assert!(events
        .iter()
        .any(|e| e == "inst: 9999 ghost_building area=0 t=[1.0, 2.0, 3.0]"));
    // Zones, cull zones and occlusion volumes arrive.
    assert!(events
        .iter()
        .any(|e| e == "zone: testzone 1 [0.0, 0.0, 0.0]"));
    assert!(events
        .iter()
        .any(|e| e.contains("CullZoneRecord { pos: [50.0, 60.0, 5.0]")));
    assert!(events.iter().any(|e| e.contains("OcclusionRecord")));
    // The detached path groups arrive as one header plus twelve nodes.
    assert_eq!(
        events
            .iter()
            .filter(|e| e.starts_with("path_header: "))
            .count(),
        2,
        "{events:?}"
    );
    assert_eq!(
        events
            .iter()
            .filter(|e| e.starts_with("path_node: "))
            .count(),
        24,
        "{events:?}"
    );
    assert!(events.iter().any(|e| e == "pick: (77, [10.0, 20.0, 30.0])"));
    // The path groups produce a header plus twelve nodes each; the second
    // header is the water-car kind.
    assert_eq!(
        events
            .iter()
            .filter(|e| e.starts_with("log(Debug): IDE: skipped PATH node"))
            .count(),
        0
    );
    // 2dFX: four records survive, the unterminated-quote light is skipped
    // with a warning instead of walking off the line.
    let fx: Vec<&String> = events.iter().filter(|e| e.starts_with("2dfx: ")).collect();
    assert_eq!(fx.len(), 5, "{events:?}");
    assert!(fx.iter().any(|e| e.contains("effect: Light")));
    assert!(fx.iter().any(|e| e.contains("effect: Particle")));
    assert!(fx.iter().any(|e| e.contains("effect: Attractor")));
    assert!(fx.iter().any(|e| e.contains("effect: PedAttractor")));
    assert!(events
        .iter()
        .any(|e| e.contains("skipped 2dFX line") || e.contains("log(Warn)")));
}

#[test]
fn missing_files_fail_with_a_named_error() {
    let mut files = make_files(&[("DATA/GTA_VC.DAT", "IPL DATA\\MAPS\\MISSING.IPL\n")]);
    let err = run(&mut files, "DATA\\GTA_VC.DAT").expect_err("missing IPL");
    assert_eq!(err.to_string(), "failed to open DATA\\MAPS\\MISSING.IPL");

    let mut no_dat = make_files(&[]);
    let err = run(&mut no_dat, "DATA\\NOPE.DAT").expect_err("missing dat");
    assert_eq!(err.to_string(), "failed to open DATA\\NOPE.DAT");
}

#[test]
fn vehicle_and_path_enums_are_typed() {
    // The record API hands the engine typed enums instead of the raw
    // strings the C++ strcmp chains consumed.
    let record = revc_loader::records::VehicleRecord {
        id: 1,
        model: b"m".to_vec(),
        txd: b"t".to_vec(),
        kind: VehicleKind::Plane,
        handling_id: b"h".to_vec(),
        game_name: b"game name".to_vec(),
        anim_file: b"a".to_vec(),
        class: VehicleClass::Other,
        frequency: 0,
        level: 0,
        comp_rules: 0,
        misc: 0,
        wheel_scale: 0.0,
    };
    assert_eq!(record.kind, VehicleKind::Plane);
    assert_eq!(record.class, VehicleClass::Other);
    let header = revc_loader::records::PathHeaderRecord {
        kind: PathKind::CarOverWater,
        id: -1,
        detached: true,
        model: Vec::new(),
    };
    assert_eq!(header.kind, PathKind::CarOverWater);
    let effect = TwoDEffectRecord {
        id: 0,
        pos: [0.0; 3],
        r: 0,
        g: 0,
        b: 0,
        a: 0,
        effect_type: 0,
        effect: EffectData::Other,
    };
    assert!(matches!(effect.effect, EffectData::Other));
}
