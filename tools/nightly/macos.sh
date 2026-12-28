#!/usr/bin/env bash
# 滚动版的 macOS 包。它编得晚，下载页在新包传上去之前一直留着上一份，发布说明里写明版本。
#   macos.sh check                    公开版缺本版的包时输出 build、sha、stamp、day
#   macos.sh carry <草稿名>           发布前把公开版现有的 macOS 包带到新草稿，由 release.sh 调用
#   macos.sh attach <提交号> <运行号>  打包本次编好的组件并上传；公开版已换新时，只在比现有的新时上传
# 后两步里除 carry 外由 nightly-macos.yml 调用。需要有发布写权限的 gh 登录。
set -euo pipefail
mode="${1:?用法：macos.sh check|carry <草稿名>|attach <提交号> <运行号>}"
field() {
    gh release view "$1" --json "$2" --jq "$3"
}
assets() {
    field "$1" assets '.assets[].name' |
        { grep -E '^mw-(nightly|server)-macos-arm64\.(zip|tar\.gz)$' || true; }
}
# 现有 macOS 包的提交号前 8 位。说明里没写的，就是随那一版补传的。
version() {
    local noted
    noted="$(field "$1" body .body | sed -n 's/^- macOS 包：版本 \([0-9a-f]\{8\}\).*/\1/p' | head -n 1)"
    if [[ -z "$noted" ]]; then
        noted="$(field "$1" targetCommitish .targetCommitish)"
    fi
    echo "${noted::8}"
}
# 换掉发布说明里的 macOS 那一行。
note() {
    local body
    body="$(mktemp)"
    { field "$1" body .body | grep -v '^- macOS 包' || true; } |
        awk -v line="$2" '{ print } /^- 构建时间/ && !done { print line; done = 1 } END { if (!done) print line }' >"$body"
    gh release edit "$1" --notes-file "$body"
    rm -f "$body"
}
older() {
    echo "- macOS 包：版本 $1（不是本版，和本版开服机联机可能不通；本版的编好后替换）。"
}

case "$mode" in
check)
    sha="$(field nightly targetCommitish .targetCommitish)"
    if [[ $(assets nightly | wc -l) -ge 2 && "$(version nightly)" == "${sha::8}" ]]; then
        echo "公开版 $sha 已有本版的 macOS 包。"
        echo "build=false" >>"${MW_OUTPUT:?}"
        exit 0
    fi
    # 标题形如“测试版 2026-01-31 (1234abcd)”，构建标记要和其他平台一致。
    day="$(field nightly name .name | sed -n 's/.* \([0-9]*\)-\([0-9]*\)-\([0-9]*\) .*/\1\2\3/p')"
    {
        echo "build=true"
        echo "sha=$sha"
        echo "day=${day:?公开版标题里没有日期}"
        echo "stamp=$day-${sha::8}"
    } >>"${MW_OUTPUT:?}"
    ;;
carry)
    draft="${2:?缺少草稿名}"
    gh release view nightly >/dev/null 2>&1 || exit 0
    names="$(assets nightly)"
    [[ -n "$names" ]] || exit 0
    have="$(version nightly)"
    dir="$(mktemp -d)"
    trap 'rm -rf "$dir"' EXIT
    while IFS= read -r name; do
        gh release download nightly --pattern "$name" --dir "$dir"
    done <<<"$names"
    gh release upload "$draft" "$dir"/* --clobber
    note "$draft" "$(older "$have")"
    ;;
attach)
    sha="${2:?缺少提交号}" run="${3:?缺少运行号}"
    gh run download "$run" --pattern 'bin-macos-arm64-*' --dir "$RUNNER_TEMP/parts"
    MW_OUTPUT="$RUNNER_TEMP/env" bash tools/release/assemble.sh "$RUNNER_TEMP/parts"
    while IFS='=' read -r key value; do export "$key=$value"; done <"$RUNNER_TEMP/env"
    # 打包只是拷文件和压缩，放在 Linux 上做，不为它再等一次 macOS 机器；按目标系统出包。
    RUNNER_OS=macOS MW_OUTPUT="$RUNNER_TEMP/packages" bash tools/release/package.sh mw-nightly-macos-arm64 \
        tools/nightly/README-测试版.txt "build $MW_BUILD commit $sha"
    while IFS='=' read -r key value; do export "$key=$value"; done <"$RUNNER_TEMP/packages"
    current="$(field nightly targetCommitish .targetCommitish)"
    line="- macOS 包：版本 ${sha::8}，和本版一致。"
    if [[ "$current" != "$sha" ]]; then
        line="$(older "${sha::8}")"
        # 编的时候公开版换新了：比页面上现有的 macOS 包新，仍然传上去。
        if [[ -n "$(assets nightly)" ]]; then
            relation="$(gh api "repos/{owner}/{repo}/compare/$(version nightly)...$sha" --jq .status)"
            if [[ "$relation" != ahead ]]; then
                echo "公开版已是 $current，现有的 macOS 包不比本次旧，不上传。"
                exit 0
            fi
        fi
    fi
    gh release upload nightly "${asset:?}" "${server_asset:?}" --clobber
    # 换过压缩格式时，旧文件名不会被覆盖掉。
    for name in $(assets nightly); do
        if [[ "$name" != "${asset##*/}" && "$name" != "${server_asset##*/}" ]]; then
            gh release delete-asset nightly "$name" --yes
        fi
    done
    note nightly "$line"
    bash tools/nightly/symbols.sh "$MW_BUILD" "$run" "$sha" macos-arm64
    ;;
*)
    echo "未知子命令：$mode" >&2
    exit 1
    ;;
esac
