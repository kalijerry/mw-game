#!/usr/bin/env bash
# 从仓库根目录调用，参数为后续步骤的环境文件。缓存不可用时仍用原编译器。
set -euo pipefail
[[ "$RUNNER_OS" == Windows && "$RUNNER_ARCH" == X64 && "${MW_WIN_CROSS:-}" != 1 ]] || exit 0
trap 'echo "::warning::编译缓存初始化失败，本次直接编译"; exit 0' ERR

version=v0.23.0
name="sccache-$version-x86_64-pc-windows-msvc"
sha=46af930d69ee37e5a2153813d726b77597517c77a01d0744c56e2d19a4e7bc9d
output="$(cygpath -au "$1")"
cache="$(cygpath -aw .nightly-cache)"
temp="$(cygpath -u "$RUNNER_TEMP")"
dir="$(mktemp -d "$temp/compiler.XXXXXXXX")"
cd "$dir"
gh release download -R mozilla/sccache "$version" -p "$name.tar.gz"
unset GH_TOKEN
printf '%s  %s\n' "$sha" "$name.tar.gz" | sha256sum --check -
tar -xzf "$name.tar.gz" "$name/sccache.exe"

# 只缓存数据。工具从本次已验真的临时目录运行，原生程序需要 Windows 绝对路径。
wrapper="$(cygpath -aw "$name/sccache.exe")"
export SCCACHE_DIR="$cache" SCCACHE_CACHE_SIZE=350M SCCACHE_IGNORE_SERVER_IO_ERROR=1
"$wrapper" --start-server
printf '%s\n' "RUSTC_WRAPPER=$wrapper" "SCCACHE_DIR=$SCCACHE_DIR" \
    "SCCACHE_CACHE_SIZE=$SCCACHE_CACHE_SIZE" "SCCACHE_IGNORE_SERVER_IO_ERROR=$SCCACHE_IGNORE_SERVER_IO_ERROR" >> "$output"
