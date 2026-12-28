# A Dolphin that was built in (dolphin.gradle.kts): its library, and DolphinEngineActivity.kt, call it by name.
-keep class org.dolphinemu.** { *; }
-keep class net.brawlonline.emissary.** { *; }
# Dolphin's own rules (dolphin/Source/Android/app/proguard-rules.pro, which a library's build doesn't pass on).
-dontwarn org.bouncycastle.jsse.**
-dontwarn org.conscrypt.**
-dontwarn org.openjsse.**
-keep class androidx.core.util.Pair {
    <init>(java.lang.Object, java.lang.Object);
}
