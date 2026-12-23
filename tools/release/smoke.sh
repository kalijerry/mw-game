#!/usr/bin/env bash
# 客户端冒烟：跑一次自检，要求写出日志且没有崩溃报告。参数为客户端可执行文件。
set -euo pipefail
binary="${1:?缺少可执行文件}"
smoke_dir="$(mktemp -d)"
trap 'rm -rf "$smoke_dir"' EXIT
MW_SAVE_DIR="$smoke_dir" "$binary" --smoke
test -s "$smoke_dir/logs/game.log"
if [[ -d "$smoke_dir/crashes" && -n "$(ls -A "$smoke_dir/crashes")" ]]; then
    echo "冒烟测试产生非预期崩溃报告" >&2
    ls -la "$smoke_dir/crashes" >&2
    exit 1
fi
