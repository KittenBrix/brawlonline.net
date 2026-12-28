import com.android.build.api.variant.ApplicationAndroidComponentsExtension
import groovy.json.JsonSlurper
import java.util.zip.ZipEntry
import java.util.zip.ZipOutputStream
import org.jetbrains.kotlin.gradle.dsl.JvmTarget

plugins {
    id("com.android.application")
    id("org.jetbrains.kotlin.android")
}

val launcher = rootDir.resolve("../../../..").canonicalFile

// The release this app is: android.lock's, as scripts/build-rust.sh gives the program. -PappBuild=<n>: a rebuild of it.
@Suppress("UNCHECKED_CAST")
val lock = JsonSlurper().parse(launcher.resolve("../android.lock")) as Map<String, Any>
val appVersion = lock["appVersion"] as String
val appBuild = providers.gradleProperty("appBuild").getOrElse("0").toInt()
val (major, minor, patch) = appVersion.split(".").map { it.toInt() }

// -Pabi=x86_64 for an emulator; both, with a comma, for either.
val appAbis = providers.gradleProperty("abi").getOrElse("arm64-v8a").split(",")

// The app's own Dolphin, in a build with -Pdolphin (settings.gradle, dolphin.gradle.kts).
val dolphin = findProject(":dolphin-host")

android {
    namespace = "net.brawlonline.tauri"
    compileSdk = 35
    buildToolsVersion = "35.0.0"
    // Strips the Rust library's debug information out of the APK (160 MB in a debug build).
    ndkVersion = "27.2.12479018"
    defaultConfig {
        applicationId = "net.brawlonline.tauri"
        minSdk = 30
        targetSdk = 35
        // iOS's formula (docs/mobile-backends.md 5.5).
        versionCode = major * 1_000_000 + minor * 10_000 + patch * 100 + appBuild
        versionName = appVersion
        ndk { abiFilters += appAbis }
        buildConfigField("boolean", "DOLPHIN", "${dolphin != null}")
    }
    buildTypes {
        getByName("release") {
            isMinifyEnabled = true
            // Dolphin's screens and androidx count on Android's own rules (enums, Parcelables, native methods; -dontwarn
            // androidx.**), as in the app that has Dolphin already.
            if (dolphin != null) proguardFile(getDefaultProguardFile("proguard-android-optimize.txt"))
            proguardFiles("proguard-tauri.pro", "proguard-launcher.pro", "proguard-dolphin.pro", *fileTree("src/main/java") { include("**/generated/*.pro") }.files.toTypedArray())
        }
    }
    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_1_8
        targetCompatibility = JavaVersion.VERSION_1_8
    }
    // DolphinTool is a program, which can only be run as a file: the native code is unpacked at the install.
    if (dolphin != null) packaging.jniLibs.useLegacyPackaging = true
    buildFeatures {
        // The `generated` Kotlin reads it.
        buildConfig = true
        // Between the launcher's process and the game's (EngineHost.kt).
        aidl = true
    }
}

kotlin {
    compilerOptions {
        jvmTarget = JvmTarget.JVM_1_8
    }
}

/** scripts/build-rust.sh, as Xcode runs its own: cargo decides what there is to do. */
abstract class BuildRust @Inject constructor(private val exec: ExecOperations) : DefaultTask() {
    @get:Internal abstract val script: RegularFileProperty
    @get:Input abstract val abis: ListProperty<String>
    @get:Input abstract val profile: Property<String>
    @get:OutputDirectory abstract val libraries: DirectoryProperty

    init {
        outputs.upToDateWhen { false }
    }

    @TaskAction
    fun build() {
        val out = libraries.get().asFile
        out.deleteRecursively()
        out.mkdirs()
        exec.exec { commandLine(listOf("bash", script.get().asFile.path, profile.get(), out.path) + abis.get()) }
    }
}

/** scripts/stage-sdl.sh: SDL's Java and the touch controls, of android.lock's EmissaryRecomp. */
abstract class StageSdl @Inject constructor(private val exec: ExecOperations) : DefaultTask() {
    @get:InputFile @get:PathSensitive(PathSensitivity.NONE) abstract val script: RegularFileProperty
    @get:Input abstract val commit: Property<String>
    @get:OutputDirectory abstract val sources: DirectoryProperty

    @TaskAction
    fun stage() {
        val out = sources.get().asFile
        out.deleteRecursively()
        out.mkdirs()
        exec.exec { commandLine("bash", script.get().asFile.path, out.path) }
    }
}

/**
 * What the Rust side reads as files, as one asset, which Bundled.kt unpacks: the page, its bridge and the icons
 * (scripts/build-page.sh made them), and the online game plugin with its manifest (`npm run stage:plugin`), which Play
 * puts on the SD card. The other files that iOS's app has for its engine are in Emissary's pack here.
 */
abstract class BundlePage : DefaultTask() {
    @get:InputDirectory @get:PathSensitive(PathSensitivity.RELATIVE) abstract val page: DirectoryProperty
    @get:InputFiles @get:PathSensitive(PathSensitivity.NAME_ONLY) abstract val plugin: ConfigurableFileCollection
    @get:InputFile @get:PathSensitive(PathSensitivity.NAME_ONLY) abstract val icon: RegularFileProperty
    @get:OutputDirectory abstract val assets: DirectoryProperty

    @TaskAction
    fun bundle() {
        val root = page.get().asFile
        for (needed in listOf("renderer/index.html", "tauri/bridge.js")) {
            if (!root.resolve(needed).isFile) throw GradleException("$needed is not in $root: run scripts/build-page.sh")
        }
        plugin.firstOrNull { !it.isFile }?.let { throw GradleException("$it is missing: run npm run stage:plugin in launcher/") }
        ZipOutputStream(assets.get().file("bundled.zip").asFile.outputStream().buffered()).use { zip ->
            fun add(file: File, name: String) {
                zip.putNextEntry(ZipEntry(name).apply { time = 0 })
                file.inputStream().use { it.copyTo(zip) }
                zip.closeEntry()
            }
            root.walk().filter { it.isFile }.sorted().forEach { add(it, "dist/" + it.relativeTo(root).invariantSeparatorsPath) }
            add(icon.get().asFile, "launcher-assets/icon.png")
            plugin.forEach { add(it, "plugins/" + it.name) }
        }
    }
}

val bundlePage = tasks.register<BundlePage>("bundlePage") {
    page = launcher.resolve("release/app/dist")
    icon = launcher.resolve("assets/icon.png")
    plugin.from(launcher.resolve("release/plugins/PPOnline.rel"), launcher.resolve("release/plugins/PPOnline.json"))
}

val stageSdl = tasks.register<StageSdl>("stageSdl") {
    script = rootDir.resolve("scripts/stage-sdl.sh")
    commit = (lock["emissary"] as Map<*, *>)["commit"] as String
}

extensions.configure<ApplicationAndroidComponentsExtension> {
    onVariants { variant ->
        val name = variant.name.replaceFirstChar { it.uppercase() }
        val buildRust = tasks.register<BuildRust>("buildRust$name") {
            script = rootDir.resolve("scripts/build-rust.sh")
            abis = appAbis
            profile = variant.buildType!!
        }
        variant.sources.jniLibs!!.addGeneratedSourceDirectory(buildRust, BuildRust::libraries)
        variant.sources.java!!.addGeneratedSourceDirectory(stageSdl, StageSdl::sources)
        variant.sources.assets!!.addGeneratedSourceDirectory(bundlePage, BundlePage::assets)
    }
}

// The Java half of the Rust crate must be of the crate's version: Cargo.lock's.
val rustlsVerifier = Regex("name = \"rustls-platform-verifier-android\"\\s+version = \"([^\"]+)\"")
    .find(providers.fileContents(layout.projectDirectory.file("../../../../Cargo.lock")).asText.get())!!.groupValues[1]

dependencies {
    implementation("org.rustls:rustls-platform-verifier:$rustlsVerifier")
    // What the `generated` Kotlin of wry and tauri uses.
    implementation("androidx.webkit:webkit:1.14.0")
    implementation("androidx.appcompat:appcompat:1.7.1")
    implementation("androidx.activity:activity-ktx:1.10.1")
    implementation("com.google.android.material:material:1.12.0")
    dolphin?.let {
        implementation(it)
        coreLibraryDesugaring("com.android.tools:desugar_jdk_libs:2.1.5")
    }
}

apply(from = file("tauri.build.gradle.kts"))
