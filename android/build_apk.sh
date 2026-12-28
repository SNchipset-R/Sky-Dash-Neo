#!/usr/bin/env bash
set -euo pipefail

PROJ_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
SDK="${ANDROID_HOME:-/home/snchipset/Android/Sdk}"
NDK="${ANDROID_NDK_HOME:-$SDK/ndk/27.2.12479018}"
BUILD_TOOLS="$SDK/build-tools/35.0.0"
PLATFORM_JAR="$SDK/platforms/android-35/android.jar"
TOOLCHAIN="$NDK/toolchains/llvm/prebuilt/linux-x86_64"
KEYSTORE="${ANDROID_KEYSTORE:-$HOME/.android/debug.keystore}"
OUT_APK="$PROJ_DIR/SkyDashNEO_v1.3.0_arm64.apk"

export ANDROID_NDK_HOME="$NDK"
export ANDROID_NDK_ROOT="$NDK"
export NDK_HOME="$NDK"
export PATH="$TOOLCHAIN/bin:$PATH"
export CC_aarch64_linux_android="$TOOLCHAIN/bin/aarch64-linux-android26-clang"
export CXX_aarch64_linux_android="$TOOLCHAIN/bin/aarch64-linux-android26-clang++"
export AR_aarch64_linux_android="$TOOLCHAIN/bin/llvm-ar"
export RANLIB_aarch64_linux_android="$TOOLCHAIN/bin/llvm-ranlib"
export CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER="$TOOLCHAIN/bin/aarch64-linux-android26-clang"
export CARGO_TARGET_AARCH64_LINUX_ANDROID_AR="$TOOLCHAIN/bin/llvm-ar"
export CARGO_TARGET_AARCH64_LINUX_ANDROID_RUSTFLAGS="-C link-arg=-Wl,-z,max-page-size=16384"

echo "[1/5] Building libsky_dash_neo.so (aarch64-linux-android, 16KB page aligned)..."
cd "$PROJ_DIR"
cargo build --release --target aarch64-linux-android --lib

BUILD_DIR="$PROJ_DIR/target/android-apk"
rm -rf "$BUILD_DIR"
mkdir -p "$BUILD_DIR/res_compiled" "$BUILD_DIR/apk_stage/lib/arm64-v8a"

echo "[2/5] Compiling Android resources with aapt2..."
"$BUILD_TOOLS/aapt2" compile --dir "$PROJ_DIR/android/res" -o "$BUILD_DIR/res_compiled/resources.zip"

echo "[3/5] Linking base APK with aapt2..."
"$BUILD_TOOLS/aapt2" link \
    -I "$PLATFORM_JAR" \
    --manifest "$PROJ_DIR/android/AndroidManifest.xml" \
    --min-sdk-version 26 \
    --target-sdk-version 34 \
    --version-code 4 \
    --version-name "1.3.0" \
    -o "$BUILD_DIR/unaligned.apk" \
    "$BUILD_DIR/res_compiled/resources.zip"

echo "[4/5] Packing lib/arm64-v8a/libsky_dash_neo.so (uncompressed) and page-aligning..."
cp "$PROJ_DIR/target/aarch64-linux-android/release/libsky_dash_neo.so" "$BUILD_DIR/apk_stage/lib/arm64-v8a/"
"$TOOLCHAIN/bin/llvm-strip" --strip-unneeded "$BUILD_DIR/apk_stage/lib/arm64-v8a/libsky_dash_neo.so"
python3 - "$BUILD_DIR/unaligned.apk" "$BUILD_DIR/apk_stage/lib/arm64-v8a/libsky_dash_neo.so" <<'PY'
import sys, zipfile
apk_path, so_path = sys.argv[1], sys.argv[2]
with zipfile.ZipFile(apk_path, "a", compression=zipfile.ZIP_STORED) as zf:
    zf.write(so_path, "lib/arm64-v8a/libsky_dash_neo.so")
PY

"$BUILD_TOOLS/zipalign" -P 16 -f -v 4 "$BUILD_DIR/unaligned.apk" "$BUILD_DIR/aligned.apk" | tail -n 15

echo "[5/5] Signing APK with apksigner..."
"$BUILD_TOOLS/apksigner" sign \
    --ks "$KEYSTORE" \
    --ks-pass pass:android \
    --key-pass pass:android \
    --ks-key-alias androiddebugkey \
    --out "$OUT_APK" \
    "$BUILD_DIR/aligned.apk"

echo "=== Verifying APK ==="
"$BUILD_TOOLS/apksigner" verify --verbose "$OUT_APK"
"$BUILD_TOOLS/aapt2" dump badging "$OUT_APK" | head -n 20
ls -lh "$OUT_APK"
