# RustLoader.cmake - optional link to the Rust data-file loader (revc-loader).
#
# When REVC_RUST_FILELOADER is ON (default) and the build targets Android
# with a usable cargo, this builds rust/crates/revc-loader as a static
# library for the current ABI, links it into the engine and defines
# REVC_RUST_FILELOADER so CFileLoader::LoadLevel routes through
# RustLoadLevel (src/core/RustLoader.cpp).
#
# Without cargo (or on non-Android builds) the engine silently falls back
# to the original C++ loader; if cargo exists but the Android target's
# standard library is missing, configuring fails with the one-liner that
# fixes it (rustup target add ...).
option(REVC_RUST_FILELOADER "Use the Rust port of the data-file loading layer (gta_vc.dat/IDE/IPL)" ON)

function(revc_link_rust_loader ENGINE_TARGET)
        if(NOT ANDROID OR NOT REVC_RUST_FILELOADER)
                return()
        endif()

        # The repo root from this module's own location (cmake/ sits at the
        # root). Gradle's externalNativeBuild anchors CMAKE_SOURCE_DIR at the
        # app module directory and pulls the game tree in with add_subdirectory,
        # so CMAKE_SOURCE_DIR can NOT be used here.
        get_filename_component(REVC_RUST_REPO_ROOT "${CMAKE_CURRENT_LIST_DIR}/.." ABSOLUTE)
        if(NOT EXISTS "${REVC_RUST_REPO_ROOT}/rust/Cargo.toml")
                message(WARNING "${REVC_RUST_REPO_ROOT}/rust/Cargo.toml not found - building with the C++ data-file loader")
                return()
        endif()

        find_program(CARGO_EXE cargo)
        if(NOT CARGO_EXE)
                message(WARNING "cargo not found - building with the C++ data-file loader instead of the Rust port (install Rust to enable it)")
                return()
        endif()

        # Map the Android ABI to a Rust target triple and the NDK's
        # (differently-spelled) clang wrapper prefix: Rust says armv7-,
        # the NDK ships armv7a-.
        if(ANDROID_ABI STREQUAL "arm64-v8a")
                set(RUST_TRIPLE aarch64-linux-android)
                set(NDK_CLANG_PREFIX aarch64-linux-android)
        elseif(ANDROID_ABI STREQUAL "armeabi-v7a")
                set(RUST_TRIPLE armv7-linux-androideabi)
                set(NDK_CLANG_PREFIX armv7a-linux-androideabi)
        elseif(ANDROID_ABI STREQUAL "x86_64")
                set(RUST_TRIPLE x86_64-linux-android)
                set(NDK_CLANG_PREFIX x86_64-linux-android)
        elseif(ANDROID_ABI STREQUAL "x86")
                set(RUST_TRIPLE i686-linux-android)
                set(NDK_CLANG_PREFIX i686-linux-android)
        else()
                message(WARNING "no Rust target for ANDROID_ABI=${ANDROID_ABI} - building with the C++ data-file loader")
                return()
        endif()

        # Locate the NDK toolchain for the linker and ar.
        if(DEFINED ENV{ANDROID_NDK} AND EXISTS "$ENV{ANDROID_NDK}")
                set(REVC_NDK "$ENV{ANDROID_NDK}")
        elseif(DEFINED ANDROID_NDK AND EXISTS "${ANDROID_NDK}")
                set(REVC_NDK "${ANDROID_NDK}")
        elseif(DEFINED CMAKE_ANDROID_NDK AND EXISTS "${CMAKE_ANDROID_NDK}")
                set(REVC_NDK "${CMAKE_ANDROID_NDK}")
        else()
                message(FATAL_ERROR "REVC_RUST_FILELOADER needs the Android NDK (set ANDROID_NDK)")
        endif()

        if(CMAKE_HOST_SYSTEM_NAME STREQUAL "Darwin")
                set(REVC_NDK_HOST darwin-x86_64)
        elseif(CMAKE_HOST_SYSTEM_NAME STREQUAL "Windows")
                set(REVC_NDK_HOST windows-x86_64)
        else()
                set(REVC_NDK_HOST linux-x86_64)
        endif()
        set(REVC_NDK_BIN "${REVC_NDK}/toolchains/llvm/prebuilt/${REVC_NDK_HOST}/bin")

        if(DEFINED ANDROID_PLATFORM_LEVEL)
                set(REVC_ANDROID_API ${ANDROID_PLATFORM_LEVEL})
        elseif(DEFINED ANDROID_PLATFORM AND ANDROID_PLATFORM MATCHES "android-([0-9]+)")
                set(REVC_ANDROID_API ${CMAKE_MATCH_1})
        else()
                set(REVC_ANDROID_API 24)
        endif()

        set(REVC_RUST_CLANG "${REVC_NDK_BIN}/${NDK_CLANG_PREFIX}${REVC_ANDROID_API}-clang")
        set(REVC_RUST_AR "${REVC_NDK_BIN}/llvm-ar")
        if(NOT EXISTS "${REVC_RUST_CLANG}")
                message(FATAL_ERROR "REVC_RUST_FILELOADER: NDK linker not found at ${REVC_RUST_CLANG}")
        endif()

        string(TOUPPER "${RUST_TRIPLE}" RUST_TRIPLE_UPPER)
        string(REPLACE "-" "_" RUST_TRIPLE_UPPER ${RUST_TRIPLE_UPPER})

        set(REVC_CARGO_TARGET_DIR "${REVC_RUST_REPO_ROOT}/rust/target")
        set(REVC_RUST_LIB "${REVC_CARGO_TARGET_DIR}/${RUST_TRIPLE}/release/librevc_loader.a")
        # Small engine helpers (CDate/CCurves/CRouteNode) and the touch
        # overlay (revc-touch): the same cargo invocation builds every
        # workspace member.
        set(REVC_RUST_UTIL_LIB "${REVC_CARGO_TARGET_DIR}/${RUST_TRIPLE}/release/librevc_util.a")
        set(REVC_RUST_TOUCH_LIB "${REVC_CARGO_TARGET_DIR}/${RUST_TRIPLE}/release/librevc_touch.a")

        # A custom target instead of a configure-time execute_process so an
        # incremental build picks up Rust source changes (cargo no-ops when
        # fresh).
        add_custom_command(
                OUTPUT "${REVC_RUST_LIB}"
                BYPRODUCTS "${REVC_RUST_UTIL_LIB}" "${REVC_RUST_TOUCH_LIB}"
                COMMAND ${CMAKE_COMMAND} -E env
                        "CARGO_TARGET_${RUST_TRIPLE_UPPER}_LINKER=${REVC_RUST_CLANG}"
                        "CARGO_TARGET_${RUST_TRIPLE_UPPER}_AR=${REVC_RUST_AR}"
                        ${CARGO_EXE} build --release --target ${RUST_TRIPLE}
                        --manifest-path ${REVC_RUST_REPO_ROOT}/rust/Cargo.toml
                        --target-dir ${REVC_CARGO_TARGET_DIR}
                WORKING_DIRECTORY ${REVC_RUST_REPO_ROOT}
                COMMENT "Building the Rust workspace (${RUST_TRIPLE}) with cargo"
                VERBATIM)
        add_custom_target(revc_rust_loader ALL DEPENDS "${REVC_RUST_LIB}")

        add_library(revc_rust STATIC IMPORTED GLOBAL)
        set_target_properties(revc_rust PROPERTIES IMPORTED_LOCATION "${REVC_RUST_LIB}")

        if(EXISTS "${REVC_RUST_REPO_ROOT}/rust/crates/revc-util/Cargo.toml")
                add_library(revc_rust_util STATIC IMPORTED GLOBAL)
                set_target_properties(revc_rust_util PROPERTIES IMPORTED_LOCATION "${REVC_RUST_UTIL_LIB}")
                target_link_libraries(${ENGINE_TARGET} PRIVATE revc_rust_util)
                target_compile_definitions(${ENGINE_TARGET} PRIVATE REVC_RUST_UTIL)
        endif()

        if(EXISTS "${REVC_RUST_REPO_ROOT}/rust/crates/revc-touch/Cargo.toml")
                add_library(revc_rust_touch STATIC IMPORTED GLOBAL)
                set_target_properties(revc_rust_touch PROPERTIES IMPORTED_LOCATION "${REVC_RUST_TOUCH_LIB}")
                target_link_libraries(${ENGINE_TARGET} PRIVATE revc_rust_touch)
                target_compile_definitions(${ENGINE_TARGET} PRIVATE REVC_RUST_TOUCH)
        endif()

        target_link_libraries(${ENGINE_TARGET} PRIVATE revc_rust)
        add_dependencies(${ENGINE_TARGET} revc_rust_loader)
        target_compile_definitions(${ENGINE_TARGET} PRIVATE REVC_RUST_FILELOADER)
        message(STATUS "Rust engine code enabled (${RUST_TRIPLE}, API ${REVC_ANDROID_API})")
endfunction()
