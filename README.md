<p align="center">
  <img src="res/images/logo_1024.png" alt="reVC logo" width="180">
</p>

<h1 align="center">reVC — Android Reborn</h1>

<p align="center">
  An Android-focused continuation of the reVC reverse-engineered Grand Theft Auto: Vice City engine.
</p>

<p align="center">
  <a href="https://github.com/RohanDaCoder/reVC-android-reborn/releases">Download APK</a>
  ·
  <a href="docs/RELEASES.md">Release and update details</a>
  ·
  <a href="CONTRIBUTING.md">Contributing</a>
</p>

## Overview

reVC — Android Reborn brings the reVC engine to Android with a dedicated Kotlin launcher, touch-first controls, controller support, and an in-app update system.

This repository is an **Android-only fork**. The shared native engine lives in `src/`; desktop and console build targets and their CI pipelines are outside this fork's scope.

## Features

- **Touch controls:** On-screen controls use the game's default button mappings, with layouts that adapt to menus, on-foot gameplay, vehicles, and cutscenes. All touch logic (layouts, gestures, editing) lives in the Rust `revc-touch` crate.
- **Direct camera control:** No camera joystick -- drag anywhere on empty screen and the camera follows your finger.
- **Advanced HUD editor:** Tap the gear to enter the editor: drag or pinch any control to move/resize it, change per-control opacity, snap to a grid, or edit the on-foot, vehicle and menu layouts from any tab -- all saved to a shareable `touchhud.ini` in the game folder.
- **Controller support:** Physical gamepads are supported, and touch controls hide automatically when a controller is connected.
- **Modern launcher:** A Kotlin/Jetpack Compose interface in reVC's own Vice City design system (no Material), with game-data status and update offers.
- **Loading screen with real progress:** The boot screen is driven by the engine itself -- it names the file or stage being loaded, shows a percentage bar, warns when the game folder looks wrong, and reports fatal errors (missing game data no longer hangs forever).
- **Dedicated update screen:** In-app updates get their own screen with live download percentage, speed, size and ETA, sha256 verification, and one-tap install.
- **Verbose logcat:** The engine and launcher log their whole story under one tag: `adb logcat -s reVC reVC-DEBUG reVC-CRASH`.
- **Crash reporter:** Java and native crashes (SIGSEGV, SIGABRT, …) show a popup with the crash reason; the full log is saved to `crash_log.txt` in the game folder, and a crash whose popup could not come up is reported on the next start.
- **Save and settings support:** Game saves and user settings are stored in the game directory; language settings use `reVC.ini`.
- **Device support:** Builds target both `armeabi-v7a` and `arm64-v8a`, with safe-area handling for display cutouts.

## Requirements

- An Android device that supports OpenGL ES 2.0.
- A legally obtained copy of **Grand Theft Auto: Vice City**. This project does not include the game's proprietary assets.
- The game files copied to `Internal Storage/reVC` on your device.

On first launch, grant the requested file access so the game can read its data directory. The launcher indicates whether the expected files are present.

## Download and update

Download the latest APK from [GitHub Releases](https://github.com/RohanDaCoder/reVC-android-reborn/releases).

Releases are built from version tags (`v*`) using GitHub Actions. The app checks a CDN-backed update feed and displays an update card when a newer version is available. Tapping it opens the dedicated update screen, which downloads with live percentage, speed, size and ETA, verifies the APK with SHA-256, and hands it to the Android package installer.

> [!IMPORTANT]
> Android only allows an update to install over an existing app when both APKs use the same signing key. Until stable release-signing secrets are configured, builds may use the debug key; in that case, you may need to uninstall the previous build before installing a differently signed release.

See [docs/RELEASES.md](docs/RELEASES.md) for the release workflow, signing setup, and update-feed details.

## Known issues

- **Some recent Samsung Exynos/Xclipse devices may crash when starting a new game.** The issue has been observed during the transition from the opening sequence into gameplay. Loading an existing save may work around it.
- The render-scale option from the predecessor Android port is not included because its required librw API was not available upstream.

Device compatibility can vary. Please include your device model, Android version, and relevant logs when reporting a reproducible issue.

## Build from source

### Prerequisites

- JDK 17
- Android SDK with platform 35
- Android NDK 27.2.12479018
- CMake 3.22.1 or newer
- Git with submodule support

### Clone

Clone the repository and initialize its submodules:

```bash
git clone --recursive https://github.com/RohanDaCoder/reVC-android-reborn.git
cd reVC-android-reborn
```

### Build

Run the Gradle tasks from the Android launcher directory:

```bash
cd android/launcher
./gradlew assembleDebug
```

The debug APK is generated by the Android Gradle build. To build a release variant locally, run:

```bash
./gradlew assembleRelease
```

You can also open `android/launcher` in Android Studio and build from there.

## Project structure

| Path | Purpose |
| --- | --- |
| `android/launcher/` | Android application, launcher UI, and Gradle build |
| `src/` | Shared native reVC engine |
| `docs/` | Project and release documentation |
| `res/images/` | Project artwork and images |

## Screenshots

<p align="center">
  <img src="https://user-images.githubusercontent.com/1521437/107714111-f84f3200-6ccc-11eb-902e-d757481d579a.png" alt="reVC gameplay screenshot" width="48%">
  <img src="https://user-images.githubusercontent.com/1521437/107714115-fa18f580-6ccc-11eb-9de5-eb4cd04865d3.png" alt="reVC gameplay screenshot" width="48%">
</p>
<p align="center">
  <img src="https://user-images.githubusercontent.com/1521437/107714103-f38a7e00-6ccc-11eb-88a3-c8c2033c51d6.png" alt="reVC gameplay screenshot" width="48%">
  <img src="https://user-images.githubusercontent.com/1521437/107714106-f4bbab00-6ccc-11eb-96a9-13821d9b9684.png" alt="reVC gameplay screenshot" width="48%">
</p>

## Project background

This fork builds on the work of the reVC reverse-engineering project and the Android port developed by the upstream contributors.

- [reVC](https://github.com/mrxenginner/reVC) — the reverse-engineered game engine.
- [librw](https://github.com/aap/librw) — the RenderWare-replacement rendering library.
- [revc-android-port-evolved](https://github.com/codepdbh/revc-android-port-evolved) — the Android port this project continues.

The Android Reborn fork focuses on maintaining the Android experience: the Kotlin/Compose launcher with its own design system, touch interface, automated releases, and in-app updates.

---

**Use only game assets from a copy of Grand Theft Auto: Vice City that you are legally entitled to use.** This repository does not distribute the original game data.
