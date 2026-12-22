#!/usr/bin/env bash
# 把分开编译的可执行文件收拢给 package.sh。从仓库根目录调用，参数为下载目录、成品目录。
# 下载目录里每个编译任务一个子目录；macOS 的两个架构名字相同，在这里合并并验证。
set -euo pipefail
in="${1:?缺少下载目录}"
out="${2:?缺少成品目录}"
mkdir -p "$out"
exe=""
[[ "$RUNNER_OS" != Windows ]] || exe=".exe"
for pair in EXE:mw-game SRV:mw-network MCP:mw-mcp INSPECTOR:mw-inspector; do
    name="${pair#*:}$exe"
    found=()
    for file in "$in"/*/"$name"; do
        [[ ! -f "$file" ]] || found+=("$file")
    done
    want=1
    [[ "$RUNNER_OS" != macOS ]] || want=2
    if [[ ${#found[@]} != "$want" ]]; then
        echo "$name 应有 $want 份，实际 ${#found[@]} 份" >&2
        exit 1
    fi
    if [[ "$RUNNER_OS" == macOS ]]; then
        lipo -create -output "$out/$name" "${found[@]}"
        codesign --force --sign - "$out/$name"
    else
        cp "${found[0]}" "$out/$name"
    fi
    chmod +x "$out/$name"
    echo "${pair%:*}=$out/$name" >> "$MW_OUTPUT"
done
# 单架构编译时没验证过，合并后的通用包在这里验。
if [[ "$RUNNER_OS" == macOS ]]; then
    bash tools/release/smoke.sh "$out/mw-game"
    bash tools/verify_server.sh "$out/mw-network"
fi
