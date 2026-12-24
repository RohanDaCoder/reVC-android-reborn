// RustLoader.cpp - the engine side of the Rust data-file loader.
//
// CFileLoader::LoadLevel delegates here when REVC_RUST_FILELOADER is
// defined: revc-loader (rust/crates/revc-loader) parses gta_vc.dat, IDE
// and IPL files and hands typed records to the callbacks below, which do
// the engine work exactly like the original sscanf-based bodies in
// FileLoader.cpp did (quirks included; see rust/PORTING.md for the
// deliberate differences).
//
// The parsing that used to be fixed-offset slicing with unchecked sscanf -
// where a malformed back.ipl line could walk a buffer off its end - now
// happens in bounds-checked Rust; anything unparsable is skipped with a
// logged warning instead of undefined behavior.

#if defined(REVC_RUST_FILELOADER) && defined(ANDROID)

#include "common.h"

#include <unistd.h>
#include <stdio.h>
#include "JavaWrapper.h"
#include "logger/log.h"

#include "main.h"
#include "General.h"
#include "Quaternion.h"
#include "ModelInfo.h"
#include "ModelIndices.h"
#include "TempColModels.h"
#include "FileMgr.h"
#include "HandlingMgr.h"
#include "CarCtrl.h"
#include "PedType.h"
#include "AnimManager.h"
#include "Game.h"
#include "RwHelper.h"
#include "NodeName.h"
#include "TxdStore.h"
#include "PathFind.h"
#include "ObjectData.h"
#include "DummyObject.h"
#include "World.h"
#include "Zones.h"
#include "ZoneCull.h"
#include "CdStream.h"
#include "FileLoader.h"
#include "MemoryHeap.h"
#include "Streaming.h"
#include "ColStore.h"
#include "Occlusion.h"

#include "RustLoader.h"
#include "rust/include/revc_loader.h"

// State of the PATH group currently being fed (set by ide_path_header,
// consumed by ide_path_node), mirroring the originals' pathType/id pair.
static int rs_pathId;
static bool rs_pathDetached;
static bool rs_pathPed;
static bool rs_pathWater;

static void
RsLog(int level, const char *msg)
{
        switch(level){
        case REVC_LOG_DEBUG:
                debug("%s\n", msg);
                break;
        case REVC_LOG_WARN:
                Logger::LogW("[RUST]: %s", msg);
                break;
        case REVC_LOG_ERROR:
                Logger::LogE("[RUST]: %s", msg);
                break;
        default:
                Logger::Log("[RUST]: %s", msg);
                break;
        }
}

static void
RsLoadingFile(const char *path)
{
        LoadingScreenLoadingFile(path);
}

static void
RsImagePath(const char *path)
{
        RwImageSetPath(path);
}

static void
RsTexdict(const char *name)
{
        PUSH_MEMID(MEMID_TEXTURES);
        RwTexDictionary *txd = CFileLoader::LoadTexDictionary(name);
        // The Rust side owns the "current" txd across the whole level load;
        // merging into it matches the original's AddTexDictionaries flow.
        CFileLoader::AddTexDictionaries(RwTexDictionaryGetCurrent(), txd);
        RwTexDictionaryDestroy(txd);
        POP_MEMID();
}

static void
RsColfile(const char *path)
{
        CFileLoader::LoadCollisionFile(path, 0);
}

static void
RsModelfile(const char *path)
{
        CFileLoader::LoadModelFile(path);
}

static void
RsHierfile(const char *path)
{
        CFileLoader::LoadClumpFile(path);
}

static void
RsSplash(void)
{
#ifndef DISABLE_LOADING_SCREEN
        LoadSplash(GetRandomSplashScreen());
#endif
}

static void
RsCdimage(const char *path)
{
        CdStreamAddImage(path);
}

static void
RsFirstIpl(void)
{
        LoadingScreenLoadingFile("Collision");
        PUSH_MEMID(MEMID_WORLD);
        CObjectData::Initialise("DATA\\OBJECT.DAT");
        CStreaming::Init();
        POP_MEMID();
        PUSH_MEMID(MEMID_COLLISION);
        CColStore::LoadAllCollision();
        POP_MEMID();
        for(int i = 0; i < MODELINFOSIZE; i++)
                if(CModelInfo::GetModelInfo(i))
                        CModelInfo::GetModelInfo(i)->ConvertAnimFileIndex();
}

static void
RsIdeObj(const RevcObjRecord *r)
{
        CSimpleModelInfo *mi = CModelInfo::AddSimpleModel(r->id);
        float dist[3];
        dist[0] = r->dist[0]; dist[1] = r->dist[1]; dist[2] = r->dist[2];
        mi->SetModelName(r->model);
        mi->SetNumAtomics(r->num_objs);
        mi->SetLodDistances(dist);
        SetModelInfoFlags(mi, r->flags);
        mi->m_firstDamaged = r->damaged;
        mi->SetTexDictionary(r->txd);
        MatchModelString(r->model, r->id);
}

static void
RsIdeTobj(const RevcTimeObjRecord *r)
{
        CTimeModelInfo *mi = CModelInfo::AddTimeModel(r->obj.id);
        CTimeModelInfo *other;
        float dist[3];
        dist[0] = r->obj.dist[0]; dist[1] = r->obj.dist[1]; dist[2] = r->obj.dist[2];
        mi->SetModelName(r->obj.model);
        mi->SetNumAtomics(r->obj.num_objs);
        mi->SetLodDistances(dist);
        SetModelInfoFlags(mi, r->obj.flags);
        mi->m_firstDamaged = r->obj.damaged;
        mi->SetTimes(r->time_on, r->time_off);
        mi->SetTexDictionary(r->obj.txd);
        other = mi->FindOtherTimeModel();
        if(other)
                other->SetOtherTimeModel(r->obj.id);
        MatchModelString(r->obj.model, r->obj.id);
}

static void
RsIdeWeap(const RevcWeaponRecord *r)
{
        CWeaponModelInfo *mi = CModelInfo::AddWeaponModel(r->id);
        mi->SetModelName(r->model);
        mi->SetNumAtomics(1);
        mi->m_lodDistances[0] = r->dist;
        mi->SetTexDictionary(r->txd);
        mi->SetAnimFile(r->anim_file);
        mi->SetColModel(&CTempColModels::ms_colModelWeapon);
        MatchModelString(r->model, r->id);
}

static void
RsIdeHier(const RevcHierRecord *r)
{
        CClumpModelInfo *mi = CModelInfo::AddClumpModel(r->id);
        mi->SetModelName(r->model);
        mi->SetTexDictionary(r->txd);
        mi->SetColModel(&CTempColModels::ms_colModelBBox);
}

static void
RsIdeCar(const RevcVehicleRecord *r)
{
        CVehicleModelInfo *mi = CModelInfo::AddVehicleModel(r->id);
        mi->SetModelName(r->model);
        mi->SetTexDictionary(r->txd);
        mi->SetAnimFile(r->anim_file);
        // The original strcpy'd a 32-byte token into a 10-byte field; the
        // Rust side keeps the token unbounded, so truncate deliberately.
        snprintf(mi->m_gameName, sizeof(mi->m_gameName), "%s", r->game_name);
        mi->m_level = r->level;
        mi->m_compRules = r->comp_rules;

        switch(r->kind){
        case REVC_VEHICLE_KIND_CAR:
                mi->m_wheelId = r->misc;
                mi->m_wheelScale = r->wheel_scale;
                mi->m_vehicleType = VEHICLE_TYPE_CAR;
                break;
        case REVC_VEHICLE_KIND_BOAT:
                mi->m_vehicleType = VEHICLE_TYPE_BOAT;
                break;
        case REVC_VEHICLE_KIND_TRAIN:
                mi->m_vehicleType = VEHICLE_TYPE_TRAIN;
                break;
        case REVC_VEHICLE_KIND_HELI:
                mi->m_vehicleType = VEHICLE_TYPE_HELI;
                break;
        case REVC_VEHICLE_KIND_PLANE:
                mi->m_planeLodId = r->misc;
                mi->m_wheelScale = 1.0f;
                mi->m_vehicleType = VEHICLE_TYPE_PLANE;
                break;
        case REVC_VEHICLE_KIND_BIKE:
                mi->m_bikeSteerAngle = r->misc;
                mi->m_wheelScale = r->wheel_scale;
                mi->m_vehicleType = VEHICLE_TYPE_BIKE;
                break;
        }

        mi->m_handlingId = mod_HandlingManager.GetHandlingId(r->handling_id);

        switch(r->vclass){
        case REVC_VEHICLE_CLASS_NORMAL:
                mi->m_vehicleClass = CCarCtrl::NORMAL; break;
        case REVC_VEHICLE_CLASS_POORFAMILY:
                mi->m_vehicleClass = CCarCtrl::POOR; break;
        case REVC_VEHICLE_CLASS_RICHFAMILY:
                mi->m_vehicleClass = CCarCtrl::RICH; break;
        case REVC_VEHICLE_CLASS_EXECUTIVE:
                mi->m_vehicleClass = CCarCtrl::EXEC; break;
        case REVC_VEHICLE_CLASS_WORKER:
                mi->m_vehicleClass = CCarCtrl::WORKER; break;
        case REVC_VEHICLE_CLASS_BIG:
                mi->m_vehicleClass = CCarCtrl::BIG; break;
        case REVC_VEHICLE_CLASS_TAXI:
                mi->m_vehicleClass = CCarCtrl::TAXI; break;
        case REVC_VEHICLE_CLASS_MOPED:
                mi->m_vehicleClass = CCarCtrl::MOPED; break;
        case REVC_VEHICLE_CLASS_MOTORBIKE:
                mi->m_vehicleClass = CCarCtrl::MOTORBIKE; break;
        case REVC_VEHICLE_CLASS_LEISUREBOAT:
                mi->m_vehicleClass = CCarCtrl::LEISUREBOAT; break;
        case REVC_VEHICLE_CLASS_WORKERBOAT:
                mi->m_vehicleClass = CCarCtrl::WORKERBOAT; break;
        case REVC_VEHICLE_CLASS_IGNORE:
                mi->m_vehicleClass = -1;
                return;
        default:
                // REVC_VEHICLE_CLASS_OTHER: no class the engine knows; leave the
                // engine-default class in place like the original's strcmp chain
                // falling through.
                break;
        }
        CCarCtrl::AddToCarArray(r->id, mi->m_vehicleClass);
        mi->m_frequency = r->frequency;
}

static void
RsIdePed(const RevcPedRecord *r)
{
        CPedModelInfo *mi = CModelInfo::AddPedModel(r->id);
        char pedType[32], pedStats[32], animGroup[32];
        int animGroupId;
        mi->SetModelName(r->model);
        mi->SetTexDictionary(r->txd);
        mi->SetAnimFile(r->anim_file);
        mi->SetColModel(&CTempColModels::ms_colModelPed1);
        // FindPedType/GetPedStatType take non-const buffers, like the
        // original sscanf targets; copy with the engine's own caps.
        snprintf(pedType, sizeof(pedType), "%s", r->ped_type);
        snprintf(pedStats, sizeof(pedStats), "%s", r->ped_stats);
        snprintf(animGroup, sizeof(animGroup), "%s", r->anim_group);
        mi->m_pedType = CPedType::FindPedType(pedType);
        mi->m_pedStatType = CPedStats::GetPedStatType(pedStats);
        for(animGroupId = 0; animGroupId < NUM_ANIM_ASSOC_GROUPS; animGroupId++)
                if(strcmp(animGroup, CAnimManager::GetAnimGroupName((AssocGroupId)animGroupId)) == 0)
                        break;
        assert(animGroupId < NUM_ANIM_ASSOC_GROUPS);
        mi->m_animGroup = animGroupId;
        mi->m_carsCanDrive = r->cars_can_drive;
        mi->radio1 = r->radio1;
        mi->radio2 = r->radio2;
}

static void
RsIdePathHeader(const RevcPathHeaderRecord *r)
{
        rs_pathId = r->detached ? -1 : r->id;
        rs_pathDetached = r->detached != 0;
        rs_pathPed = r->kind == REVC_PATH_PED;
        rs_pathWater = r->kind == REVC_PATH_CAR_OVER_WATER;
}

static void
RsIdePathNode(const RevcPathNodeRecord *r)
{
        // Same dispatch the originals did on the header's path type: ped
        // groups store ped nodes, car groups (over water or not) store car
        // nodes; the header id (-1 when detached) picks attached vs detached.
        if(rs_pathPed){
                if(rs_pathDetached)
                        ThePaths.StoreDetachedNodeInfoPed(r->node, r->n_type, r->next,
                                r->x, r->y, r->z, r->width, !!r->cross, !!(r->flags&1),
                                !!(r->flags&4), r->spawn_rate*15.0f);
                else
                        ThePaths.StoreNodeInfoPed(rs_pathId, r->node, r->n_type, r->next,
                                r->x, r->y, r->z, r->width, !!r->cross, r->spawn_rate*15.0f);
        }else{
                if(rs_pathDetached)
                        ThePaths.StoreDetachedNodeInfoCar(r->node, r->n_type, r->next,
                                r->x, r->y, r->z, r->width, r->num_left, r->num_right,
                                !!(r->flags&1), !!(r->flags&4), r->speed, !!(r->flags&2),
                                rs_pathWater, r->spawn_rate * 15.0f, false);
                else
                        ThePaths.StoreNodeInfoCar(rs_pathId, r->node, r->n_type, r->next,
                                r->x, r->y, r->z, 0, r->num_left, r->num_right,
                                !!(r->flags&1), !!(r->flags&4), r->speed, !!(r->flags&2),
                                rs_pathWater, r->spawn_rate * 15.0f);
        }
}

static void
RsIde2dfx(const Revc2dEffectRecord *r)
{
        CBaseModelInfo *mi = CModelInfo::GetModelInfo(r->id);
        if(mi == nil){
                // A 2dFX line whose model id was never defined used to deref
                // nil here; skip it visibly instead.
                debug("2dfx %d can't find a modelinfo\n", r->id);
                return;
        }

        CTxdStore::PushCurrentTxd();
        CTxdStore::SetCurrentTxd(CTxdStore::FindTxdSlot("particle"));

        C2dEffect *effect = CModelInfo::Get2dEffectStore().Alloc();
        mi->Add2dEffect(effect);
        effect->pos = CVector(r->pos[0], r->pos[1], r->pos[2]);
        effect->col = CRGBA(r->r, r->g, r->b, r->a);
        effect->type = r->effect_type;

        switch(r->kind){
        case REVC_2DFX_LIGHT:
                effect->light.corona = RwTextureRead(r->corona, nil);
                effect->light.shadow = RwTextureRead(r->shadow, nil);
                effect->light.dist = r->light_dist;
                effect->light.range = r->light_range;
                effect->light.size = r->light_size;
                effect->light.shadowSize = r->light_shadow_size;
                effect->light.shadowIntensity = r->light_shadow_intensity;
                effect->light.lightType = r->light_type;
                effect->light.roadReflection = r->light_road_reflection;
                effect->light.flareType = r->light_flare;
                if(r->light_flags & LIGHTFLAG_FOG_ALWAYS)
                        effect->light.flags = r->light_flags & ~LIGHTFLAG_FOG_NORMAL;
                else
                        effect->light.flags = r->light_flags;
                break;
        case REVC_2DFX_PARTICLE:
                effect->particle.particleType = r->particle_type;
                effect->particle.dir.x = r->particle_dir[0];
                effect->particle.dir.y = r->particle_dir[1];
                effect->particle.dir.z = r->particle_dir[2];
                effect->particle.scale = r->particle_scale;
                break;
        case REVC_2DFX_ATTRACTOR:
                effect->attractor.dir.x = r->attractor_dir[0];
                effect->attractor.dir.y = r->attractor_dir[1];
                effect->attractor.dir.z = r->attractor_dir[2];
                effect->attractor.type = r->attractor_type;
#ifdef FIX_BUGS
                effect->attractor.probability = Clamp(r->attractor_probability, 0, 255);
#else
                effect->attractor.probability = r->attractor_probability;
#endif
                break;
        case REVC_2DFX_PED_ATTRACTOR:
                effect->pedattr.queueDir.x = r->pedattr_queue_dir[0];
                effect->pedattr.queueDir.y = r->pedattr_queue_dir[1];
                effect->pedattr.queueDir.z = r->pedattr_queue_dir[2];
                effect->pedattr.useDir.x = r->pedattr_use_dir[0];
                effect->pedattr.useDir.y = r->pedattr_use_dir[1];
                effect->pedattr.useDir.z = r->pedattr_use_dir[2];
                effect->pedattr.type = r->pedattr_type;
                break;
        default:
                // REVC_2DFX_OTHER: the base fields are all the original set too.
                break;
        }

        CTxdStore::PopCurrentTxd();
}

static void
RsIdeDone(int minId, int maxId)
{
        int id;
        for(id = minId; id <= maxId; id++){
                CSimpleModelInfo *mi = (CSimpleModelInfo*)CModelInfo::GetModelInfo(id);
                if(mi && mi->IsBuilding())
                        mi->SetupBigBuilding(minId, maxId);
        }
}

static void
RsIplInst(const RevcInstanceRecord *r)
{
        CSimpleModelInfo *mi = (CSimpleModelInfo*)CModelInfo::GetModelInfo(r->id);
        CEntity *entity;
        RwV3d trans, scale, axis;
        RwMatrix *xform;
        float angle;

        // The original bracketed the whole scene load with MEMID_WORLD; here
        // each record carries it (a finer granularity, same tags).
        PUSH_MEMID(MEMID_WORLD);

        if(mi == nil){
                POP_MEMID();
                return;
        }
        assert(mi->IsSimple());

        if(!CStreaming::IsObjectInCdImage(r->id))
                debug("Not in cdimage %s\n", mi->GetModelName());

        trans.x = r->trans[0]; trans.y = r->trans[1]; trans.z = r->trans[2];
        scale.x = r->scale[0]; scale.y = r->scale[1]; scale.z = r->scale[2];
        axis.x = r->axis[0]; axis.y = r->axis[1]; axis.z = r->axis[2];
        angle = -RADTODEG(2.0f * Acos(r->angle));
        xform = RwMatrixCreate();
        RwMatrixRotate(xform, &axis, angle, rwCOMBINEREPLACE);
        RwMatrixTranslate(xform, &trans, rwCOMBINEPOSTCONCAT);

        if(mi->GetObjectID() == -1){
                if(ThePaths.IsPathObject(r->id)){
                        entity = new CTreadable;
                        if(entity)
                                ThePaths.RegisterMapObject((CTreadable*)entity);
                }else
                        entity = new CBuilding;
                // The building/treadable pools are fixed-size and their
                // operator new is nothrow: it returns nil when full
                // (modded data packs exceed the vanilla caps). Skip the
                // instance instead of dereferencing nil below.
                if(entity == nil){
                        debug("RsIplInst: out of building pool slots, skipping id %d\n", r->id);
                        RwMatrixDestroy(xform);
                        POP_MEMID();
                        return;
                }
                entity->SetModelIndexNoCreate(r->id);
                entity->GetMatrix() = CMatrix(xform);
                entity->m_level = CTheZones::GetLevelFromPosition(&entity->GetPosition());
                entity->m_area = r->area;
                if(mi->IsBuilding()){
                        if(mi->m_isBigBuilding)
                                entity->SetupBigBuilding();
                        if(mi->m_isSubway)
                                entity->bIsSubway = true;
                }
                if(mi->GetLargestLodDistance() < 2.0f)
                        entity->bIsVisible = false;
                CWorld::Add(entity);

                CColModel *col = entity->GetColModel();
                // A model with no collision data at all (m_colModel never set --
                // e.g. its COLFILE never loaded) is a legitimate case the engine
                // already anticipates elsewhere; this just didn't check for it.
                if(col == nil)
                        entity->bUsesCollision = false;
                else{
                        if(col->numSpheres || col->numBoxes || col->numTriangles){
                                if(col->level != 0)
                                        CColStore::GetBoundingBox(col->level).ContainRect(entity->GetBoundRect());
                        }else
                                entity->bUsesCollision = false;

                        if(entity->GetPosition().z + col->boundingBox.min.z < 6.0f)
                                entity->bUnderwater = true;
                }
        }else{
                entity = new CDummyObject;
                // Same nothrow-pool exhaustion as above (dummy pool).
                if(entity == nil){
                        debug("RsIplInst: out of dummy pool slots, skipping id %d\n", r->id);
                        RwMatrixDestroy(xform);
                        POP_MEMID();
                        return;
                }
                entity->SetModelIndexNoCreate(r->id);
                entity->GetMatrix() = CMatrix(xform);
                CWorld::Add(entity);
                if(IsGlass(entity->GetModelIndex()) && !mi->m_isArtistGlass)
                        entity->bIsVisible = false;
                entity->m_level = CTheZones::GetLevelFromPosition(&entity->GetPosition());
                entity->m_area = r->area;
        }

        RwMatrixDestroy(xform);
        POP_MEMID();
}

static void
RsIplZone(const RevcZoneRecord *r)
{
        // CreateZone takes a writable name, like the original sscanf target;
        // copy with the engine's own zone-name cap.
        char name[24];
        snprintf(name, sizeof(name), "%s", r->name);
        CTheZones::CreateZone(name, (eZoneType)r->type,
                r->min[0], r->min[1], r->min[2],
                r->max[0], r->max[1], r->max[2], (eLevelName)r->level);
}

static void
RsIplCull(const RevcCullZoneRecord *r)
{
        CCullZones::AddCullZone(CVector(r->pos[0], r->pos[1], r->pos[2]),
                r->min[0], r->max[0], r->min[1], r->max[1], r->min[2], r->max[2],
                r->flags, r->wanted_level_drop);
}

static void
RsIplPick(const RevcPickupRecord *r)
{
        // The original parsed and discarded pickup lines; keep the parity.
}

static void
RsIplOccl(const RevcOcclusionRecord *r)
{
        COcclusion::AddOne(r->pos[0], r->pos[1], r->pos[2] + r->height/2.0f,
                r->width, r->length, r->height, r->angle);
}

static void
RsHaltWithLoadingError(const char *reason)
{
        char message[512];
        snprintf(message, sizeof(message),
                 "Failed to load game data: %s.\n"
                 "The game data folder seems incomplete or corrupted --\n"
                 "re-check the files you copied into it.",
                 reason);
        if(g_pJavaWrapper)
                g_pJavaWrapper->EngineError(message);
        Logger::CrashLog("[ERROR]: Rust loader: %s", reason);
        while(true)
                sleep(3600);
}

void
RustLoadLevel(const char *filename)
{
        RwTexDictionary *savedTxd;
        RevcLoaderCallbacks cbs;
        char err[256];

        debug("RustLoadLevel: %s\n", filename);

        savedTxd = RwTexDictionaryGetCurrent();
        if(savedTxd == nil){
                savedTxd = RwTexDictionaryCreate();
                RwTexDictionarySetCurrent(savedTxd);
        }

        revc_rs_init(CFileMgr::GetRootDirName());

        memset(&cbs, 0, sizeof(cbs));
        cbs.log = RsLog;
        cbs.loading_file = RsLoadingFile;
        cbs.image_path = RsImagePath;
        cbs.texdict = RsTexdict;
        cbs.colfile = RsColfile;
        cbs.modelfile = RsModelfile;
        cbs.hierfile = RsHierfile;
        cbs.splash = RsSplash;
        cbs.cdimage = RsCdimage;
        cbs.first_ipl = RsFirstIpl;
        cbs.ide_obj = RsIdeObj;
        cbs.ide_tobj = RsIdeTobj;
        cbs.ide_weap = RsIdeWeap;
        cbs.ide_hier = RsIdeHier;
        cbs.ide_car = RsIdeCar;
        cbs.ide_ped = RsIdePed;
        cbs.ide_path_header = RsIdePathHeader;
        cbs.ide_path_node = RsIdePathNode;
        cbs.ide_2dfx = RsIde2dfx;
        cbs.ide_done = RsIdeDone;
        cbs.ipl_inst = RsIplInst;
        cbs.ipl_zone = RsIplZone;
        cbs.ipl_cull = RsIplCull;
        cbs.ipl_pick = RsIplPick;
        cbs.ipl_occl = RsIplOccl;

        if(revc_rs_load_level(filename, &cbs, err, sizeof(err)) != 0)
                RsHaltWithLoadingError(err);

        RwTexDictionarySetCurrent(savedTxd);

        int i;
        for(i = 1; i < COLSTORESIZE; i++)
                if(CColStore::GetSlot(i))
                        CColStore::GetBoundingBox(i).Grow(120.0f);
        CWorld::RepositionCertainDynamicObjects();
        CColStore::RemoveAllCollision();
}

#endif // REVC_RUST_FILELOADER && ANDROID
