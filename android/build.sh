#!/usr/bin/env bash
# Linux x86_64 with JDK 21, SDK 36, NDK r27d, zip and Rust + Android targets.
set -euo pipefail
cd "$(dirname "$0")"
BT=${BT:-${ANDROID_SDK_ROOT:?}/build-tools/36.0.0}
PLATFORM=${PLATFORM:-${ANDROID_SDK_ROOT:?}/platforms/android-36/android.jar}
NDK=${NDK:-${ANDROID_NDK_HOME:?}/toolchains/llvm/prebuilt/linux-x86_64}
export PATH="$BT:$NDK/bin:$PATH"
export CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER=aarch64-linux-android26-clang
export CARGO_TARGET_ARMV7_LINUX_ANDROIDEABI_LINKER=armv7a-linux-androideabi26-clang
export CARGO_TARGET_I686_LINUX_ANDROID_LINKER=i686-linux-android26-clang
export CARGO_TARGET_X86_64_LINUX_ANDROID_LINKER=x86_64-linux-android26-clang
unset CARGO_BUILD_TARGET
export CARGO_TARGET_DIR="$PWD/target"
javac_cmd=(java --module jdk.compiler/com.sun.tools.javac.Main)
rm -rf build/{test,classes,content,gen}
mkdir -p build/{test,classes,content,gen}
cargo test --locked --lib
cargo build --release --locked
"${javac_cmd[@]}" -d build/test java/io/github/amitbhai51c/discordmint/Mint.java test/BridgeTest.java
java -ea -cp build/test -Djava.library.path=target/release io.github.amitbhai51c.discordmint.BridgeTest

triples=(aarch64-linux-android armv7-linux-androideabi x86_64-linux-android i686-linux-android)
abis=(arm64-v8a armeabi-v7a x86_64 x86)
targets=()
for target in "${triples[@]}"; do targets+=(--target "$target"); done
RUSTFLAGS="-C link-arg=-Wl,-z,max-page-size=16384 -C link-arg=-Wl,-soname,libmint.so" \
    cargo build --release --locked "${targets[@]}"
for n in "${!abis[@]}"; do
    dest="build/content/lib/${abis[n]}"
    mkdir -p "$dest"
    cp "target/${triples[n]}/release/libmint.so" "$dest/"
done
aapt2 compile --dir res -o build/res.zip
aapt2 link -I "$PLATFORM" --manifest AndroidManifest.xml -o build/raw.apk \
    --java build/gen -A assets build/res.zip
mapfile -t sources < <(find java build/gen -name '*.java')
"${javac_cmd[@]}" -encoding UTF-8 -source 8 -target 8 -Xlint:-options \
    -bootclasspath "$PLATFORM:$BT/core-lambda-stubs.jar" -d build/classes "${sources[@]}"
mapfile -t classes < <(find build/classes -name '*.class')
d8 --release --min-api 26 --lib "$PLATFORM" --output build/content "${classes[@]}"
(cd build/content && zip -q -0 -r ../raw.apk classes.dex lib)
zipalign -f -P 16 4 build/raw.apk build/aligned.apk
if [[ -z ${MINT_KEYSTORE:-} ]]; then
    echo "Unsigned package created at build/aligned.apk. Set MINT_KEYSTORE and MINT_PASSWORD_FILE to sign."
    exit 0
fi
apk=build/DiscordMint-1.2.0.apk
apksigner sign --ks "$MINT_KEYSTORE" --ks-pass "file:${MINT_PASSWORD_FILE:?}" \
    --ks-key-alias mint --out "$apk" build/aligned.apk
apksigner verify --verbose --print-certs "$apk"
zipalign -c -P 16 4 "$apk"
aapt2 dump badging "$apk" | grep -E '^(package:|minSdkVersion:|targetSdkVersion:|application-label:|launchable-activity:|native-code:)'
