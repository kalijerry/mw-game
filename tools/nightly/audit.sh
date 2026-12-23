#!/usr/bin/env bash
# 发布后的试玩自查：跑 Linux 客户端，报告挂到公开版上。参数为运行号、提交号。
set -euo pipefail
run="${1:?缺少运行号}"
sha="${2:?缺少提交号}"
sudo apt-get update
sudo apt-get install -y --no-install-recommends libasound2-dev libudev-dev libvulkan1 mesa-vulkan-drivers fonts-wqy-zenhei
gh run download "$run" --name bin-linux-x64-client --dir client/target/release
chmod +x client/target/release/mw-game
out="$(mktemp -d)"
status=0
client/target/release/mw-game --audit "$out" || status=$?
cat "$out/REPORT.md"
d=mw-audit-report
mkdir -p "$d"
cp -r "$out"/. "$d/"
echo "commit $sha" > "$d/BUILD.txt"
zip -qr "$d.zip" "$d"
# 期间公开版可能已换成更新的一轮，那就不往上写。
if [[ "$(gh release view nightly --json targetCommitish --jq .targetCommitish)" == "$sha" ]]; then
    gh release upload nightly "$d.zip" --clobber
    if [[ "$status" != 0 ]]; then
        gh release view nightly --json body --jq .body > notes.md
        printf '\n试玩自查有失败项，详见附件 mw-audit-report.zip。\n' >> notes.md
        gh release edit nightly --notes-file notes.md
    fi
fi
exit "$status"
