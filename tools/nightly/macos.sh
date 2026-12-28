#!/usr/bin/env bash
# 给公开的滚动版补传 macOS 包，由 nightly-macos.yml 调用。
#   macos.sh check                    公开版缺包时输出 build、sha、stamp、day
#   macos.sh attach <提交号> <运行号>  打包本次编好的组件，公开版仍是该提交才上传
# 需要有发布写权限的 gh 登录。
set -euo pipefail
mode="${1:?用法：macos.sh check|attach <提交号> <运行号>}"
field() {
    gh release view nightly --json "$1" --jq "$2"
}

case "$mode" in
check)
    sha="$(field targetCommitish .targetCommitish)"
    names="$(field assets '.assets[].name')"
    if grep -qxF mw-nightly-macos-arm64.zip <<<"$names" &&
        grep -qxF mw-server-macos-arm64.zip <<<"$names"; then
        echo "公开版 $sha 已有 macOS 包。"
        echo "build=false" >>"${MW_OUTPUT:?}"
        exit 0
    fi
    # 标题形如“测试版 2026-01-31 (1234abcd)”，构建标记要和其他平台一致。
    day="$(field name .name | sed -n 's/.* \([0-9]*\)-\([0-9]*\)-\([0-9]*\) .*/\1\2\3/p')"
    {
        echo "build=true"
        echo "sha=$sha"
        echo "day=${day:?公开版标题里没有日期}"
        echo "stamp=$day-${sha::8}"
    } >>"${MW_OUTPUT:?}"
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
    current="$(field targetCommitish .targetCommitish)"
    if [[ "$current" != "$sha" ]]; then
        echo "公开版已是 $current，本次的包不再补传。"
        exit 0
    fi
    gh release upload nightly "${asset:?}" "${server_asset:?}" --clobber
    bash tools/nightly/symbols.sh "$MW_BUILD" "$run" "$sha" macos-arm64
    ;;
*)
    echo "未知子命令：$mode" >&2
    exit 1
    ;;
esac
