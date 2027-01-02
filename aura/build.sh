#!/bin/bash
# Compila o fork: primeiro o programa nativo, depois o darner.exe que o leva dentro.
set -e
# R: a pasta acima da do codigo; dentro dela ficam tambem d3d12 (o Agility SDK) e, se houver, aura.pipelines.
R="$(cd "$(dirname "$0")/../.." && pwd)"; M="$(cygpath -m "$R")"; W="$(cygpath -w "$(cd "$(dirname "$0")/.." && pwd)")"; export CARGO_BUILD_JOBS=${JOBS:-10} CARGO_TARGET_DIR=$M/target-native
export RUSTFLAGS="--remap-path-prefix=$W=. --remap-path-prefix=$(cygpath -w "$R")=. --remap-path-prefix=$(cygpath -w ~/.cargo)=cargo --remap-path-prefix=$(cygpath -w ~/.rustup)=rustup"
export CFLAGS="/d1trimfile:$W\\" CXXFLAGS="/d1trimfile:$W\\"
export DARNER_BUILD_ID=v2.0.2
cd "$W/native"; date; cargo build --release --locked -p darner-native --target x86_64-pc-windows-msvc
export DARNER_NATIVE_DIR=$M/target-native/x86_64-pc-windows-msvc/release CARGO_TARGET_DIR=$M/target
export DARNER_D3D12_DIR=$M/d3d12
[ -f "$R"/aura.pipelines ] && export DARNER_NATIVE_LIST=$M/aura.pipelines
cd "$W"; date; cargo build --release --locked -p darner; date; ls -la "$R"/target/release/darner.exe
