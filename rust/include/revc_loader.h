/*
 * revc_loader.h - C ABI of the Rust data-file loader (revc-loader).
 *
 * The Rust side is the single source of truth: rust/crates/revc-loader/src/ffi.rs
 * declares #[repr(C)] twins of every type below, in the same field order.
 * Any change here must be mirrored there (and vice versa); the alignment and
 * padding rules of #[repr(C)] match the C compiler's on every ABI the engine
 * builds for (armv7, aarch64).
 *
 * Strings passed to callbacks are NUL-terminated and only valid for the
 * duration of that callback; the engine copies anything it wants to keep.
 */
#ifndef REVC_LOADER_H
#define REVC_LOADER_H

#include <stddef.h>
#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

/* Log levels for RevcLoaderCallbacks.log. */
#define REVC_LOG_DEBUG 0
#define REVC_LOG_INFO  1
#define REVC_LOG_WARN  2
#define REVC_LOG_ERROR 3

/* Vehicle body kinds (RevcVehicleRecord.kind). */
#define REVC_VEHICLE_KIND_CAR   0
#define REVC_VEHICLE_KIND_BOAT  1
#define REVC_VEHICLE_KIND_TRAIN 2
#define REVC_VEHICLE_KIND_HELI  3
#define REVC_VEHICLE_KIND_PLANE 4
#define REVC_VEHICLE_KIND_BIKE  5

/* Vehicle traffic classes (RevcVehicleRecord.vclass); OTHER means the line
 * carried no class the engine recognizes and the engine-default class
 * stays in place, like the original strcmp chain falling through. */
#define REVC_VEHICLE_CLASS_NORMAL       0
#define REVC_VEHICLE_CLASS_POORFAMILY  1
#define REVC_VEHICLE_CLASS_RICHFAMILY   2
#define REVC_VEHICLE_CLASS_EXECUTIVE    3
#define REVC_VEHICLE_CLASS_WORKER       4
#define REVC_VEHICLE_CLASS_BIG          5
#define REVC_VEHICLE_CLASS_TAXI         6
#define REVC_VEHICLE_CLASS_MOPED        7
#define REVC_VEHICLE_CLASS_MOTORBIKE    8
#define REVC_VEHICLE_CLASS_LEISUREBOAT  9
#define REVC_VEHICLE_CLASS_WORKERBOAT  10
#define REVC_VEHICLE_CLASS_IGNORE     11
#define REVC_VEHICLE_CLASS_OTHER      255

/* 2d-effect payload kinds (Revc2dEffectRecord.kind). */
#define REVC_2DFX_LIGHT          0
#define REVC_2DFX_PARTICLE      1
#define REVC_2DFX_ATTRACTOR     2
#define REVC_2DFX_PED_ATTRACTOR 3
#define REVC_2DFX_OTHER        255

/* Path group kinds (RevcPathHeaderRecord.kind). */
#define REVC_PATH_PED           0
#define REVC_PATH_CAR           1
#define REVC_PATH_CAR_OVER_WATER 2

typedef struct RevcObjRecord {
        int32_t id;
        const char *model;
        const char *txd;
        int32_t num_objs;
        float dist[3];
        uint32_t flags;
        int32_t damaged;
} RevcObjRecord;

typedef struct RevcTimeObjRecord {
        RevcObjRecord obj;
        int32_t time_on;
        int32_t time_off;
} RevcTimeObjRecord;

typedef struct RevcWeaponRecord {
        int32_t id;
        const char *model;
        const char *txd;
        const char *anim_file;
        float dist;
} RevcWeaponRecord;

typedef struct RevcHierRecord {
        int32_t id;
        const char *model;
        const char *txd;
} RevcHierRecord;

typedef struct RevcVehicleRecord {
        int32_t id;
        const char *model;
        const char *txd;
        const char *anim_file;
        const char *handling_id;
        const char *game_name; /* underscores already replaced by spaces */
        uint8_t kind;
        uint8_t vclass;
        uint32_t frequency;
        int32_t level;
        uint32_t comp_rules;
        int32_t misc;
        float wheel_scale;
} RevcVehicleRecord;

typedef struct RevcPedRecord {
        int32_t id;
        const char *model;
        const char *txd;
        const char *ped_type;
        const char *ped_stats;
        const char *anim_group;
        int32_t cars_can_drive;
        const char *anim_file;
        int32_t radio1;
        int32_t radio2;
} RevcPedRecord;

typedef struct RevcPathHeaderRecord {
        uint8_t kind;
        uint8_t detached; /* nonzero for the detached groups an IPL carries */
        int32_t id;
        const char *model;
} RevcPathHeaderRecord;

typedef struct RevcPathNodeRecord {
        uint8_t node; /* index inside its group, 0..11 */
        int32_t n_type;
        int32_t next;
        int32_t cross;
        float x, y, z;
        float width;
        int32_t num_left;
        int32_t num_right;
        int32_t speed;
        int32_t flags;
        float spawn_rate;
} RevcPathNodeRecord;

typedef struct Revc2dEffectRecord {
        int32_t id;
        float pos[3];
        int32_t r, g, b, a;
        uint8_t effect_type;
        uint8_t kind;
        const char *corona; /* empty string when not a light */
        const char *shadow;
        float light_dist;
        float light_range;
        float light_size;
        float light_shadow_size;
        int32_t light_shadow_intensity;
        int32_t light_type;
        int32_t light_road_reflection;
        int32_t light_flare;
        int32_t light_flags;
        int32_t particle_type;
        float particle_dir[3];
        float particle_scale;
        int32_t attractor_type;
        float attractor_dir[3];
        int32_t attractor_probability;
        int32_t pedattr_type;
        float pedattr_queue_dir[3];
        float pedattr_use_dir[3];
} Revc2dEffectRecord;

typedef struct RevcInstanceRecord {
        int32_t id;
        const char *name;
        uint8_t has_area;
        float area;
        float trans[3];
        float scale[3];
        float axis[3];
        float angle;
} RevcInstanceRecord;

typedef struct RevcZoneRecord {
        const char *name;
        int32_t type;
        float min[3];
        float max[3];
        int32_t level;
} RevcZoneRecord;

typedef struct RevcCullZoneRecord {
        float pos[3];
        float min[3];
        float max[3];
        int32_t flags;
        int32_t wanted_level_drop;
} RevcCullZoneRecord;

typedef struct RevcPickupRecord {
        int32_t id;
        float pos[3];
} RevcPickupRecord;

typedef struct RevcOcclusionRecord {
        float pos[3];
        float width;
        float length;
        float height;
        float angle;
} RevcOcclusionRecord;

/*
 * The engine's callback table. A null function pointer is a no-op.
 * Rust owns every argument for the duration of the call only.
 */
typedef struct RevcLoaderCallbacks {
        void (*log)(int level, const char *message);
        void (*loading_file)(const char *path);

        /* gta_vc.dat directives */
        void (*image_path)(const char *path);
        void (*texdict)(const char *name);
        void (*colfile)(const char *path);
        void (*modelfile)(const char *path);
        void (*hierfile)(const char *path);
        void (*splash)(void);
        void (*cdimage)(const char *path);
        void (*first_ipl)(void); /* streaming/collision setup before the first scene */

        /* IDE records */
        void (*ide_obj)(const RevcObjRecord *record);
        void (*ide_tobj)(const RevcTimeObjRecord *record);
        void (*ide_weap)(const RevcWeaponRecord *record);
        void (*ide_hier)(const RevcHierRecord *record);
        void (*ide_car)(const RevcVehicleRecord *record);
        void (*ide_ped)(const RevcPedRecord *record);
        void (*ide_path_header)(const RevcPathHeaderRecord *record);
        void (*ide_path_node)(const RevcPathNodeRecord *record);
        void (*ide_2dfx)(const Revc2dEffectRecord *record);
        void (*ide_done)(int min_id, int max_id);

        /* IPL records */
        void (*ipl_inst)(const RevcInstanceRecord *record);
        void (*ipl_zone)(const RevcZoneRecord *record);
        void (*ipl_cull)(const RevcCullZoneRecord *record);
        void (*ipl_pick)(const RevcPickupRecord *record);
        void (*ipl_occl)(const RevcOcclusionRecord *record);
} RevcLoaderCallbacks;

/*
 * Sets the game root directory (pass CFileMgr::GetRootDirName(), i.e. the
 * STORAGE_ROOT the launcher bound). Safe to call repeatedly.
 */
void revc_rs_init(const char *root_dir);

/*
 * Loads a .dat level file and everything it references, exactly like
 * CFileLoader::LoadLevel. Returns 0 on success; on failure returns -1 and
 * fills err (NUL-terminated, up to err_len bytes) with the reason -- the
 * equivalent of the old OpenDataFileOrHalt failure the engine turns into a
 * visible error message.
 */
int revc_rs_load_level(const char *dat_path,
                       const RevcLoaderCallbacks *callbacks,
                       char *err,
                       size_t err_len);

/*
 * CIniFile::LoadIniFile's parse half: reads gta3.ini from the game root
 * and writes the clamped ped/car multipliers (defaults in, values out;
 * a missing file or an unparsable line keeps what came in). Null outputs
 * are simply not written.
 */
void revc_rs_load_ini_file(float default_ped,
                           float default_car,
                           float *out_ped,
                           float *out_car);

#ifdef __cplusplus
}
#endif

#endif /* REVC_LOADER_H */
