#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")"
toolchain="$(rustc -vV | tr -d '\r')"
echo "$toolchain"
if [[ -n "${1:-}" ]] && ! grep -Fqx "host: $1" <<<"$toolchain"; then
    echo "预期构建目标为 $1，请核对执行环境。" >&2
    exit 1
fi
# 调试信息占目标目录的大头，全部测试编完会写满容器运行器的盘，CI 上关掉。
if [[ -n "${CI:-}" ]]; then export CARGO_PROFILE_DEV_DEBUG=0 CARGO_INCREMENTAL=0; fi
# 格式或静态检查不过也照样跑测试，一次报出全部失败项。
failed=()
cargo fmt --all -- --check || failed+=(格式)
cargo clippy --all-targets --locked -- -D warnings || failed+=(静态检查)
cargo test --locked --no-fail-fast || failed+=(测试)
bash ../tools/verify_server.sh target/debug/mw-network || failed+=(开服验证)
if ((${#failed[@]})); then
    echo "失败项：${failed[*]}" >&2
    exit 1
fi
