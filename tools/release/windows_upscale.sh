#!/usr/bin/env bash
# 仅供 Windows x64 客户端打包。三个文件取自同一次发布，升级时一起核对许可和摘要。
set -euo pipefail
dest="${1:?缺少客户端目录}"
version=v3.0.2
commit=8fe81bdbbaf00b3c1b733fd0d830c333dc84e6f0
dll_sha=251659dd84a3e84de67c886a4186e01f3eca49b00641906fe38bb6b807e5d5b7
tmp="$(mktemp -d)"
trap 'rm -rf -- "$tmp"' EXIT

fetch() {
    local path="$1" digest="$2" name="${1##*/}" url
    # 只用已有的发布工具查询上游原始文件地址，二进制下载不传令牌或经过文本转换。
    url="$(gh api "repos/intel/xess/contents/$path?ref=$commit" --jq '.download_url')"
    if [[ "$url" != https://* ]]; then
        echo "无法获取超分文件地址：$path" >&2
        exit 1
    fi
    curl -q --fail --silent --show-error --location --proto '=https' --proto-redir '=https' \
        --retry 3 --retry-max-time 180 --connect-timeout 15 --max-time 180 \
        --output "$tmp/$name" "$url"
    (cd "$tmp" && printf '%s  %s\n' "$digest" "$name" | sha256sum --check -)
}

fetch LICENSE.txt 784be42c39a4a4d03cf85d88e15e59d75828fca773ce45b8dbfffbd7eaf208df
fetch third-party-programs.txt e8d8899dbfc4de0e8ca25560be9358e03c1405d7c956d20a1838c3c709b9b51c
fetch bin/libxess.dll "$dll_sha"

# 全部校验通过后才将原始文件放入包中。运行库只从主程序旁加载。
mkdir -p "$dest/licenses/XeSS"
cp "$tmp/LICENSE.txt" "$tmp/third-party-programs.txt" "$dest/licenses/XeSS/"
cp "$tmp/libxess.dll" "$dest/"
printf '\nlibxess.dll 许可及第三方声明见 licenses/XeSS/。\n' >> "$dest/第三方许可证.txt"
printf 'libxess.dll sdk=%s commit=%s sha256=%s\n' "$version" "$commit" "$dll_sha" >> "$dest/BUILD.txt"
