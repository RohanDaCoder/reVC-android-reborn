//! Rust layout probe - prints the same sizes/offsets as
//! `scripts/layout_probe.c` so the C header and the `#[repr(C)]` twins can
//! be diffed. Run both and compare the output; the offsets only agree
//! between C and Rust for the same platform.

use std::mem::{offset_of, size_of};

use revc_loader::ffi::*;

macro_rules! field {
    ($t:ty, $f:ident) => {
        println!(
            "{}.{} = {}",
            stringify!($t),
            stringify!($f),
            offset_of!($t, $f)
        );
    };
}
macro_rules! size {
    ($t:ty) => {
        println!("sizeof({}) = {}", stringify!($t), size_of::<$t>());
    };
}

fn main() {
    size!(RevcObjRecord);
    field!(RevcObjRecord, model);
    field!(RevcObjRecord, txd);
    field!(RevcObjRecord, num_objs);
    field!(RevcObjRecord, dist);
    field!(RevcObjRecord, flags);
    field!(RevcObjRecord, damaged);

    size!(RevcTimeObjRecord);
    field!(RevcTimeObjRecord, obj);
    field!(RevcTimeObjRecord, time_on);
    field!(RevcTimeObjRecord, time_off);

    size!(RevcWeaponRecord);
    size!(RevcHierRecord);

    size!(RevcVehicleRecord);
    field!(RevcVehicleRecord, anim_file);
    field!(RevcVehicleRecord, handling_id);
    field!(RevcVehicleRecord, game_name);
    field!(RevcVehicleRecord, kind);
    field!(RevcVehicleRecord, vclass);
    field!(RevcVehicleRecord, frequency);
    field!(RevcVehicleRecord, level);
    field!(RevcVehicleRecord, comp_rules);
    field!(RevcVehicleRecord, misc);
    field!(RevcVehicleRecord, wheel_scale);

    size!(RevcPedRecord);
    field!(RevcPedRecord, ped_type);
    field!(RevcPedRecord, ped_stats);
    field!(RevcPedRecord, anim_group);
    field!(RevcPedRecord, cars_can_drive);
    field!(RevcPedRecord, anim_file);
    field!(RevcPedRecord, radio1);
    field!(RevcPedRecord, radio2);

    size!(RevcPathHeaderRecord);
    field!(RevcPathHeaderRecord, kind);
    field!(RevcPathHeaderRecord, detached);
    field!(RevcPathHeaderRecord, id);
    field!(RevcPathHeaderRecord, model);

    size!(RevcPathNodeRecord);
    field!(RevcPathNodeRecord, node);
    field!(RevcPathNodeRecord, n_type);
    field!(RevcPathNodeRecord, x);
    field!(RevcPathNodeRecord, spawn_rate);

    size!(Revc2dEffectRecord);
    field!(Revc2dEffectRecord, effect_type);
    field!(Revc2dEffectRecord, kind);
    field!(Revc2dEffectRecord, corona);
    field!(Revc2dEffectRecord, shadow);
    field!(Revc2dEffectRecord, light_dist);
    field!(Revc2dEffectRecord, particle_type);
    field!(Revc2dEffectRecord, attractor_type);
    field!(Revc2dEffectRecord, pedattr_type);
    field!(Revc2dEffectRecord, pedattr_use_dir);

    size!(RevcInstanceRecord);
    field!(RevcInstanceRecord, name);
    field!(RevcInstanceRecord, has_area);
    field!(RevcInstanceRecord, area);
    field!(RevcInstanceRecord, trans);
    field!(RevcInstanceRecord, scale);
    field!(RevcInstanceRecord, axis);
    field!(RevcInstanceRecord, angle);

    size!(RevcZoneRecord);
    field!(RevcZoneRecord, name);
    field!(RevcZoneRecord, kind);
    field!(RevcZoneRecord, min);
    field!(RevcZoneRecord, max);
    field!(RevcZoneRecord, level);

    size!(RevcCullZoneRecord);
    size!(RevcPickupRecord);
    size!(RevcOcclusionRecord);

    size!(RevcLoaderCallbacks);
    field!(RevcLoaderCallbacks, log);
    field!(RevcLoaderCallbacks, loading_file);
    field!(RevcLoaderCallbacks, image_path);
    field!(RevcLoaderCallbacks, texdict);
    field!(RevcLoaderCallbacks, colfile);
    field!(RevcLoaderCallbacks, modelfile);
    field!(RevcLoaderCallbacks, hierfile);
    field!(RevcLoaderCallbacks, splash);
    field!(RevcLoaderCallbacks, cdimage);
    field!(RevcLoaderCallbacks, first_ipl);
    field!(RevcLoaderCallbacks, ide_obj);
    field!(RevcLoaderCallbacks, ide_tobj);
    field!(RevcLoaderCallbacks, ide_weap);
    field!(RevcLoaderCallbacks, ide_hier);
    field!(RevcLoaderCallbacks, ide_car);
    field!(RevcLoaderCallbacks, ide_ped);
    field!(RevcLoaderCallbacks, ide_path_header);
    field!(RevcLoaderCallbacks, ide_path_node);
    field!(RevcLoaderCallbacks, ide_2dfx);
    field!(RevcLoaderCallbacks, ide_done);
    field!(RevcLoaderCallbacks, ipl_inst);
    field!(RevcLoaderCallbacks, ipl_zone);
    field!(RevcLoaderCallbacks, ipl_cull);
    field!(RevcLoaderCallbacks, ipl_pick);
    field!(RevcLoaderCallbacks, ipl_occl);
}
