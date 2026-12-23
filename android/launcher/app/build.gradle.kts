import org.jetbrains.kotlin.gradle.dsl.JvmTarget

plugins {
    alias(libs.plugins.android.application)
    alias(libs.plugins.kotlin.android)
    alias(libs.plugins.kotlin.compose)
}

// Tag-based releases (see .github/workflows/release.yml) pass these as Gradle
// properties; local/manual builds fall back to the checked-in defaults below.
// Do not hand-bump the defaults for releases -- create a v* tag instead.
val releaseVersionName: String = (findProperty("androidVersionName") as String?) ?: "1.0.11"
val releaseVersionCode: Int = (findProperty("androidVersionCode") as String?)?.toInt() ?: 12

// Optional release signing, wired from CI secrets (REVC_KEYSTORE_PATH etc.).
// When absent (e.g. local builds) the release build is signed with the debug
// keystore, exactly like the old Groovy setup. In-app updates only install
// over an APK signed with the SAME key, so real releases must use the secrets.
val releaseKeystorePath = System.getenv("REVC_KEYSTORE_PATH")
val releaseStorePassword = System.getenv("REVC_KEYSTORE_PASSWORD")
val releaseKeyAlias = System.getenv("REVC_KEY_ALIAS")
val releaseKeyPassword = System.getenv("REVC_KEY_PASSWORD")
val hasReleaseSigning = !releaseKeystorePath.isNullOrEmpty() &&
        !releaseStorePassword.isNullOrEmpty() &&
        !releaseKeyAlias.isNullOrEmpty() &&
        !releaseKeyPassword.isNullOrEmpty()

android {
    namespace = "com.revc.game"
    compileSdk = 35

    defaultConfig {
        applicationId = "com.revc.game"
        minSdk = 24
        targetSdk = 35
        versionCode = releaseVersionCode
        versionName = releaseVersionName

        ndkVersion = "27.2.12479018"

        testInstrumentationRunner = "androidx.test.runner.AndroidJUnitRunner"

        ndk {
            abiFilters += listOf("armeabi-v7a", "arm64-v8a")
        }

        // This repo only ever builds the standard (unmodified) edition --
        // the Long Night edition, its own separate app, lives in
        // codepdbh/revc-long-night-experimental-port. TouchControlsView
        // is shared source between the two, gated on this flag.
        buildConfigField("boolean", "IS_LONG_NIGHT_EDITION", "false")

        // Folder (in the root of external storage) where the user drops their
        // legally-owned GTA:VC game files. The engine is pointed at it via the
        // "--dir" argument (see GameActivity.getArguments()).
        buildConfigField("String", "GAME_FOLDER_NAME", "\"reVC\"")
    }

    signingConfigs {
        if (hasReleaseSigning) {
            create("ciRelease") {
                storeFile = file(releaseKeystorePath!!)
                storePassword = releaseStorePassword
                keyAlias = releaseKeyAlias
                keyPassword = releaseKeyPassword
            }
        }
    }

    buildTypes {
        release {
            signingConfig = if (hasReleaseSigning) {
                signingConfigs.getByName("ciRelease")
            } else {
                signingConfigs.getByName("debug")
            }

            externalNativeBuild {
                cmake {
                    cppFlags += listOf("-O3", "-fvisibility=hidden")
                }
            }

            isDebuggable = false
            isMinifyEnabled = true
            isShrinkResources = true
            isJniDebuggable = false
            isRenderscriptDebuggable = false

            proguardFiles(
                getDefaultProguardFile("proguard-android-optimize.txt"),
                "proguard-rules.pro"
            )
        }

        debug {
            signingConfig = signingConfigs.getByName("debug")

            externalNativeBuild {
                cmake {
                    cppFlags += listOf("-g", "-DDEBUG")
                }
            }

            isDebuggable = true
            isMinifyEnabled = false
            isJniDebuggable = true
            isRenderscriptDebuggable = true
        }
    }

    packaging {
        resources {
            excludes += "META-INF/*"
        }

        // Vendored prebuilt libs (SDL2, mpg123 -- see vendor/sdl2, vendor/mpg123)
        // ship with 4KB-aligned ELF LOAD segments, not the 16KB AGP's default
        // packaging (targetSdk 35+: libs stored uncompressed and mmap()'d
        // straight out of the APK zip) expects on a page-size-strict device.
        // That mismatch is the likely cause of a real (if intermittent) crash
        // seen on a 16KB-page Android 16 device -- first cold launch (APK's
        // zip freshly mmap'd) failed, a relaunch (already extracted/cached by
        // then) didn't. Forcing legacy packaging extracts the .so files to
        // the app's normal filesystem data dir at install time instead, where
        // they're loaded like any other file (no zip-entry alignment
        // requirement) -- sidesteps the whole class of bug without needing to
        // rebuild or hand-patch the vendored binaries.
        jniLibs {
            useLegacyPackaging = true
        }
    }

    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_11
        targetCompatibility = JavaVersion.VERSION_11
    }

    kotlin {
        compilerOptions {
            jvmTarget.set(JvmTarget.JVM_11)
        }
    }

    externalNativeBuild {
        cmake {
            path = file("CMakeLists.txt")
            version = "3.22.1"
        }
    }

    buildFeatures {
        viewBinding = true
        buildConfig = true
        // Compose WITHOUT Material 3: the app draws its own design system
        // (see ui/theme and ui/components). Do not enable material3 here.
        compose = true
    }

    sourceSets {
        getByName("main") {
            jniLibs.srcDir("jniLibs")
        }
    }
}

dependencies {
    implementation(fileTree(mapOf("dir" to "libs", "include" to listOf("*.jar"))))

    implementation(libs.appcompat)
    implementation(libs.material)
    implementation(libs.constraintlayout)

    // Compose stack, deliberately Material-free: reVC ships its own
    // Vice-City design system built on ui + foundation + animation.
    implementation(platform(libs.compose.bom))
    implementation(libs.compose.ui)
    implementation(libs.compose.ui.graphics)
    implementation(libs.compose.foundation)
    implementation(libs.compose.animation)
    implementation(libs.activity.compose)
    implementation(libs.lifecycle.runtime.compose)
    implementation(libs.lifecycle.runtime.ktx)
    implementation(libs.coroutines.android)
    implementation(libs.core.ktx)
    debugImplementation(libs.compose.ui.tooling)
    implementation(libs.compose.ui.tooling.preview)

    testImplementation(libs.junit)
    androidTestImplementation(libs.ext.junit)
    androidTestImplementation(libs.espresso.core)
}
