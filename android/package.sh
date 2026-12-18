#!/usr/bin/env bash
# One locally signed evaluation APK. The signing key stays outside the repo.
set -euo pipefail
src=$(cd "$(dirname "$0")" && pwd)
work=$(realpath "${1:?pass the guest and runtime work directory}")
tools=${BUILD_TOOLS:-"${ANDROID_HOME:?}/build-tools/36.0.0"}
platform=${ANDROID_JAR:-"${ANDROID_HOME:?}/platforms/android-36/android.jar"}
if [[ ! -f "$work/runtime/lib/arm64-v8a/libloader.so" ]]; then
    python3 -B "$src/guest/lar_notices.py" "$work"
fi
stage=$(mktemp -d "$work/package.XXXXXXXX")
cd "$stage"
mkdir classes dex
"$tools/aapt2" compile --dir "$src/app/res" -o resources.zip
"$tools/aapt2" link -o base.apk -I "$platform" --manifest "$src/app/AndroidManifest.xml" \
    --java generated --version-code 2 --version-name 0.3.4-experimental resources.zip
mapfile -t files < <(find "$src/app/src" generated -type f -name '*.java')
javac --release 17 -encoding UTF-8 -Xlint:all -Werror -classpath "$platform" -d classes "${files[@]}"
"$tools/d8" --min-api 28 --lib "$platform" --output dex $(find classes -name '*.class')
(cd dex && zip -q ../base.apk classes.dex)
cd "$work"
test -s assets/kernel && test -s assets/boot.cpio.gz && test -s assets/disk.gz || exit 1
gzip -t assets/disk.gz
test -s runtime/lib/arm64-v8a/libqemu.so
(cd runtime/lib/arm64-v8a && sha256sum --quiet --check "$work/runtime-notices/runtime.sha256")
zip -q -r -1 -n .gz "$stage/base.apk" assets/kernel assets/boot.cpio.gz assets/disk.gz assets/guest-notices
mkdir -p "$stage/assets/runtime-notices"
cp -R runtime-notices/. "$stage/assets/runtime-notices/"
cp "$src/THIRD_PARTY.md" "$stage/assets/runtime-notices/THIRD_PARTY.md"
(cd "$stage" && zip -q -r -1 base.apk assets/runtime-notices)
(cd runtime && zip -q -1 "$stage/base.apk" lib/arm64-v8a/*.so)
"$tools/zipalign" -P 16 -f 4 "$stage/base.apk" "$stage/aligned.apk"
if [[ ! -e evaluation.p12 ]]; then
    keytool -genkeypair -keystore evaluation.p12 -storepass android -alias evaluation \
        -keyalg RSA -keysize 3072 -dname 'CN=LarOS local test' -validity 365
fi
apk="$work/laros-arm64-test.apk"
"$tools/apksigner" sign --ks evaluation.p12 --ks-pass pass:android --out "$apk" "$stage/aligned.apk"
"$tools/apksigner" verify --verbose "$apk"
"$tools/zipalign" -P 16 -c 4 "$apk"
"$tools/aapt" dump badging "$apk" | grep -E "^(package|native-code|sdkVersion|targetSdkVersion)"
python3 -B "$src/tests/apk.py" "$apk"
sha256sum "$apk"
