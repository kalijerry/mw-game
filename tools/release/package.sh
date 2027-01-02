#!/usr/bin/env bash
# 从仓库根目录调用，参数为成品目录、随包说明文件、构建记录。
set -euo pipefail
d="${1:?缺少成品目录}"
# 7z 会更新现有归档并保留旧条目，拒绝把本地实验库或旧版文件带进新包。
if [[ "$RUNNER_OS" == Windows && ( -e "$d" || -e "$d.zip" ) ]]; then
    echo "请使用新的 Windows 客户端输出目录和归档名：$d" >&2
    exit 1
fi
# 不复用上次打包的材质目录，避免归档带上已经下架的层。
mkdir -p "$d/assets"
mkdir "$d/assets/packs"
cp -r assets/packs/default assets/packs/modern "$d/assets/packs/"
cp -r assets/fonts "$d/assets/"
# 开源库要求随副本附版权与许可声明。
cp THIRD_PARTY_LICENSES.txt "$d/第三方许可证.txt"
cp "$2" "$d/"
cp docs/guides/devtools.md "$d/开发者工具说明.md"
printf '%s\n' "$3" > "$d/BUILD.txt"
if [[ "$RUNNER_OS" == Windows ]]; then
    cp "$MCP" "$d/mw-mcp.exe"
    cp "$EXE" "$d/mw-game.exe"
    cp "$SRV" "$d/mw-network.exe"
    if [[ -n "${RELAY:-}" ]]; then cp "$RELAY" "$d/mw-relayd.exe"; fi
    if [[ -n "${INSPECTOR:-}" ]]; then cp "$INSPECTOR" "$d/mw-inspector.exe"; fi
    if [[ -n "${AGENT:-}" ]]; then cp "$AGENT" "$d/mw-agent.exe"; fi
    bash tools/release/windows_upscale.sh "$d"
    # 可选渲染库只由原生 Windows 滚动版传入；装入或复核不过就停止打包。
    if [[ -n "${MW_NATIVE_BUNDLE:-}" ]]; then python -B client/native/nightly.py install "$MW_NATIVE_BUNDLE" "$d"; fi
    # 固定中文文件名编码，确保跨系统解压也能找到说明和许可索引。
    7z a -tzip -mcu=on "$d.zip" "./$d" > /dev/null
    if [[ -n "${MW_NATIVE_BUNDLE:-}" ]]; then python -B client/native/nightly.py verify "$d.zip"; fi
    echo "asset=$d.zip" >> "$MW_OUTPUT"
else
    cp "$MCP" "$d/mw-mcp"
    cp "$EXE" "$d/mw-game"
    cp "$SRV" "$d/mw-network"
    chmod +x "$d/mw-game" "$d/mw-network" "$d/mw-mcp"
    if [[ -n "${RELAY:-}" ]]; then
        cp "$RELAY" "$d/mw-relayd"
        chmod +x "$d/mw-relayd"
    fi
    if [[ -n "${INSPECTOR:-}" ]]; then
        cp "$INSPECTOR" "$d/mw-inspector"
        chmod +x "$d/mw-inspector"
    fi
    if [[ -n "${AGENT:-}" ]]; then
        cp "$AGENT" "$d/mw-agent"
        chmod +x "$d/mw-agent"
    fi
    if [[ "$RUNNER_OS" == macOS ]]; then
        python3 -B tools/release/zip_dir.py "$d" "$d.zip"
        echo "asset=$d.zip" >> "$MW_OUTPUT"
    else
        tar czf "$d.tar.gz" "$d"
        echo "asset=$d.tar.gz" >> "$MW_OUTPUT"
    fi
fi
# 只开服的人下载这个小包，不用带上整个游戏。
server="${1#mw-}"
bash tools/release/server_package.sh "mw-server-${server#nightly-}" "$3"
