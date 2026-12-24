#include "common.h"

#include "IniFile.h"

#include "CarCtrl.h"
#include "FileMgr.h"
#include "main.h"
#include "Population.h"

#ifdef REVC_RUST_UTIL
#include "rust/include/revc_loader.h"
#endif

float CIniFile::PedNumberMultiplier = 0.6f;
float CIniFile::CarNumberMultiplier = 0.6f;

void CIniFile::LoadIniFile()
{
#ifdef REVC_RUST_UTIL
        // The parse half (open, read two lines, clamp to [0.5, 3.0]) lives in
        // the revc-loader crate, resolved against the game root like every
        // other data file. Engine globals stay here.
        revc_rs_init(CFileMgr::GetRootDirName());
        revc_rs_load_ini_file(PedNumberMultiplier, CarNumberMultiplier,
                &PedNumberMultiplier, &CarNumberMultiplier);
#else
        CFileMgr::SetDir("");
        int f = CFileMgr::OpenFile("gta3.ini", "r");
        if (f){
                CFileMgr::ReadLine(f, gString, 200);
                sscanf(gString, "%f", &PedNumberMultiplier);
                PedNumberMultiplier = Min(3.0f, Max(0.5f, PedNumberMultiplier));
                CFileMgr::ReadLine(f, gString, 200);
                sscanf(gString, "%f", &CarNumberMultiplier);
                CarNumberMultiplier = Min(3.0f, Max(0.5f, CarNumberMultiplier));
                CFileMgr::CloseFile(f);
        }
#endif

        CPopulation::MaxNumberOfPedsInUse = DEFAULT_MAX_NUMBER_OF_PEDS * PedNumberMultiplier;
        CPopulation::MaxNumberOfPedsInUseInterior = DEFAULT_MAX_NUMBER_OF_PEDS_INTERIOR * PedNumberMultiplier;
        CCarCtrl::MaxNumberOfCarsInUse = DEFAULT_MAX_NUMBER_OF_CARS * CarNumberMultiplier;
}
