#!/bin/sh
set -e
cd "$(dirname "$0")/.."
target=x86_64-pc-windows-gnu
out=target/cross
mkdir -p "$out"
x86_64-w64-mingw32-dlltool -d cross/WebView2Loader.def -D WebView2Loader.dll --output-delaylib "$out/libWebView2Loader.dll.a"
registry="${CARGO_HOME:-$HOME/.cargo}"
cargo fetch --locked --target $target
cp "$registry"/registry/src/*/webview2-com-sys-*/x64/WebView2Loader.dll "$out/"
export SOURCE_DATE_EPOCH="${SOURCE_DATE_EPOCH:-1798329600}"
export RUSTFLAGS="-L native=$PWD/$out --remap-path-prefix=$PWD=app --remap-path-prefix=$registry=cargo --remap-path-prefix=$(rustc --print sysroot)=rust -C link-arg=-Wl,--no-insert-timestamp"
cargo build --release --locked --target $target
cargo metadata --format-version 1 --locked --filter-platform $target > "$out/packages.json"
