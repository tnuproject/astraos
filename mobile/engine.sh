#!/bin/sh
# SysBoard for the processors of phones, laid where the Android part looks for it.
# Needs rustup and the NDK (ANDROID_NDK_HOME): engine.sh [aarch64] [x86_64]
set -e
cd "$(dirname "$0")/.."; N=$(ls -d "$ANDROID_NDK_HOME"/toolchains/llvm/prebuilt/*/bin | head -1); OUT=mobile/android/app/src/main/jniLibs
for x in ${@:-aarch64 x86_64}; do
  case $x in aarch64) t=aarch64-linux-android; d=arm64-v8a ;; x86_64) t=x86_64-linux-android; d=x86_64 ;; esac
  u=$(echo $t | tr - _); U=$(echo $u | tr a-z A-Z); c=$N/${t}30
  export "CC_$u=$c-clang" "AR_$u=$N/llvm-ar" "CARGO_TARGET_${U}_LINKER=$c-clang"
  # (phones with pages of 16 KB want it laid out for them)
  RUSTFLAGS="-C link-arg=-Wl,-z,max-page-size=16384" cargo build --release --locked -p sysboard-mobile --lib --features tls --target $t
  mkdir -p $OUT/$d; "$N/llvm-strip" -o $OUT/$d/libsysboard.so target/$t/release/libsysboard.so
done
