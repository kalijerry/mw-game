#!/usr/bin/env bash
# 试玩只读本次构建；仅发布完成后的汇总任务可向当前公开版附加报告。
set -euo pipefail
case "${1:?缺少自查步骤}" in
run)
    run="${2:?缺少运行号}"
    case "${MW_AUDIT_ONLY:-}" in
        world|blocks-a|blocks-b) ;;
        *) echo "未知的自查分组" >&2; exit 2 ;;
    esac
    sudo apt-get update
    sudo apt-get install -y --no-install-recommends libasound2-dev libudev-dev libvulkan1 mesa-vulkan-drivers fonts-wqy-zenhei
    gh run download "$run" --name bin-linux-x64-client --dir client/target/release
    unset GH_TOKEN
    chmod +x client/target/release/mw-game
    client/target/release/mw-game --audit audit-out
    ;;
publish)
    sha="${2:?缺少提交号}"
    status="${3:?缺少自查结果}"
    current="$(gh release view nightly --json targetCommitish --jq .targetCommitish)"
    [[ "$current" == "$sha" ]] || exit 0
    gh release upload nightly mw-audit-report.zip --clobber
    if [[ "$status" != 0 ]]; then
        gh release view nightly --json body --jq .body > notes.md
        printf '\n试玩自查有失败项，详见附件 mw-audit-report.zip。\n' >> notes.md
        current="$(gh release view nightly --json targetCommitish --jq .targetCommitish)"
        [[ "$current" == "$sha" ]] || exit 0
        gh release edit nightly --notes-file notes.md
    fi
    ;;
*) echo "未知自查步骤：$1" >&2; exit 2 ;;
esac
