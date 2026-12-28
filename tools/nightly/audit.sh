#!/usr/bin/env bash
# 试玩只读本次构建；报告只留在运行页面，发布完成后的汇总任务仅在有失败时往公开版说明里注明。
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
    if [[ "$status" != 0 ]]; then
        gh release view nightly --json body --jq .body > notes.md
        printf '\n试玩自查有失败项，报告在本次打包运行页面的产物 mw-audit-report 里（保留 3 天）。\n' >> notes.md
        current="$(gh release view nightly --json targetCommitish --jq .targetCommitish)"
        [[ "$current" == "$sha" ]] || exit 0
        gh release edit nightly --notes-file notes.md
    fi
    ;;
*) echo "未知自查步骤：$1" >&2; exit 2 ;;
esac
