#!/bin/sh
# What is written in Rust, for the processors of phones, laid where the Android parts look for it: SysBoard, and the player of the
# apps that people write in Lyra (PARTS="sysboard player").
# Needs rustup and the NDK (ANDROID_NDK_HOME): engine.sh [aarch64] [x86_64]
set -e
cd "$(dirname "$0")/.."; N=$(ls -d "$ANDROID_NDK_HOME"/toolchains/llvm/prebuilt/*/bin | head -1)
for x in ${@:-aarch64 x86_64}; do
  case $x in aarch64) t=aarch64-linux-android; d=arm64-v8a ;; x86_64) t=x86_64-linux-android; d=x86_64 ;; esac
  u=$(echo $t | tr - _); U=$(echo $u | tr a-z A-Z); c=$N/${t}30
  export "CC_$u=$c-clang" "AR_$u=$N/llvm-ar" "CARGO_TARGET_${U}_LINKER=$c-clang"
  for p in ${PARTS:-sysboard player}; do
    case $p in sysboard) what="-p sysboard-mobile --features tls"; out=mobile/android/app/src/main/jniLibs/$d ;; player) what="-p player"; out=mobile/android/player/src/main/jniLibs/$d ;; esac
    # (phones with pages of 16 KB want it laid out for them)
    RUSTFLAGS="-C link-arg=-Wl,-z,max-page-size=16384" cargo build --release --locked $what --lib --target $t
    mkdir -p $out; "$N/llvm-strip" -o $out/lib$p.so target/$t/release/lib$p.so
  done
done
