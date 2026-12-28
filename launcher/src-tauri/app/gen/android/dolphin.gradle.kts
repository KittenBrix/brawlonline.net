// build.gradle.kts of a build with Dolphin in the app (settings.gradle, -Pdolphin): the plugins at the versions of Dolphin's
// own build (dolphin/Source/Android/gradle/libs.versions.toml: agp, kotlin), and what the app needs beside it.
// scripts/gradle-dolphin.sh has the properties that go with these versions.
import com.android.build.api.variant.ApplicationAndroidComponentsExtension
import com.android.build.api.variant.LibraryAndroidComponentsExtension

plugins {
    id("com.android.application") version "9.2.1" apply false
    id("com.android.library") version "9.2.1" apply false
    id("org.jetbrains.kotlin.android") version "2.4.0" apply false
    id("org.jetbrains.kotlin.plugin.compose") version "2.4.0" apply false
    id("org.jetbrains.kotlin.plugin.serialization") version "2.4.0" apply false
}

allprojects {
    repositories {
        google()
        mavenCentral()
        // As in build.gradle.kts.
        exclusiveContent {
            forRepository {
                maven("https://raw.githubusercontent.com/rustls/rustls-platform-verifier/maven-archive/android-release-support/maven/")
            }
            filter { includeGroup("org.rustls") }
        }
    }
}

subprojects {
    plugins.withId("com.android.application") {
        extensions.configure<ApplicationAndroidComponentsExtension> {
            finalizeDsl {
                it.compileSdk = 37
                it.buildToolsVersion = "37.0.0"
                it.ndkVersion = "30.0.15729638"
                it.compileOptions.isCoreLibraryDesugaringEnabled = true
            }
        }
    }
    plugins.withId("com.android.library") {
        // Dolphin's build file relies on the Kotlin that newer Android plugins bring; the `tauri` crate's library names its own,
        // and the two don't go together in one build (android.builtInKotlin).
        if (name == "dolphin") pluginManager.apply("org.jetbrains.kotlin.android")
        extensions.configure<LibraryAndroidComponentsExtension> {
            finalizeDsl {
                it.compileSdk = 37
                it.buildToolsVersion = "37.0.0"
            }
        }
    }
}

tasks.register("clean").configure {
    delete("build")
}
