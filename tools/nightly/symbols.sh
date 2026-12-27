#!/usr/bin/env bash
# 把本次滚动版各平台的符号和还原工具归档到固定的 symbols 发布页，按构建标记取用。
#   symbols.sh <构建标记> <运行号> <提交号> [平台...]（默认 Windows 和 Linux）
# 每个平台留最近 KEEP 份。需要有发布写权限的 gh 登录。
set -euo pipefail
stamp="${1:?缺少构建标记}" run="${2:?缺少运行号}" sha="${3:?缺少提交号}"
keep="${SYMBOLS_KEEP:-60}"
shift 3
platforms=("$@")
[[ ${#platforms[@]} -gt 0 ]] || platforms=(windows-x64 linux-x64)
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT

assets=()
for platform in "${platforms[@]}"; do
    gh run download "$run" --pattern "sym-$platform-*" --dir "$work/parts-$platform"
    name="mw-symbols-$platform-$stamp"
    mkdir "$work/$name"
    cp "$work/parts-$platform"/*/* "$work/$name/"
    # 上传下载不保留执行位。
    for tool in "$work/$name/mw-symbolize"; do
        [[ ! -f "$tool" ]] || chmod +x "$tool"
    done
    if [[ $platform == windows-x64 ]]; then
        (cd "$work" && zip -qr "$name.zip" "$name")
        assets+=("$work/$name.zip")
    else
        tar czf "$work/$name.tar.gz" -C "$work" "$name"
        assets+=("$work/$name.tar.gz")
    fi
done

gh release view symbols >/dev/null 2>&1 ||
    gh release create symbols --prerelease --latest=false --target "$sha" --title "符号归档" \
        --notes "排查崩溃用，玩游戏不需要下载。按崩溃报告 commit 行的构建标记下载同名包，用法见开发者工具说明。"
gh release upload symbols "${assets[@]}" --clobber

gh release view symbols --json assets \
    --jq '.assets | sort_by(.createdAt) | reverse | .[].name' >"$work/names"
for platform in "${platforms[@]}"; do
    { grep "^mw-symbols-$platform-" "$work/names" || true; } | tail -n "+$((keep + 1))" |
        while IFS= read -r old; do
            gh release delete-asset symbols "$old" --yes
        done
done
