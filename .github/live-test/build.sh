set -euo pipefail
cd "$(dirname "$0")"
bt=$(ls -d "$ANDROID_HOME"/build-tools/3[4-9]* | sort -V | tail -1); pf=$(ls -d "$ANDROID_HOME"/platforms/android-3[5-9] | sort -V | head -1)/android.jar
mkdir -p out/c && javac -Xlint:-options -source 17 -target 17 -cp "$pf" -d out/c *.java
"$bt/d8" --min-api 30 --lib "$pf" --output out $(find out/c -name '*.class')
"$bt/aapt2" link -I "$pf" --manifest AndroidManifest.xml -o out/a.apk
(cd out && zip -q a.apk classes.dex)
"$bt/zipalign" -f 4 out/a.apk out/live.apk
keytool -genkeypair -keystore out/k.jks -storepass throwaway -keypass throwaway -alias k -keyalg RSA -dname CN=test 2>/dev/null
"$bt/apksigner" sign --ks out/k.jks --ks-pass pass:throwaway out/live.apk
