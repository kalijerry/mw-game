#!/usr/bin/env bash
# 两个发版入口共用。各阶段单独执行，档案优化参数不会带进其他工作区。
set -euo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")/../.."

# 设了 MW_SYMBOLS 时另存一份行号符号（见 symbols.sh），交给玩家的程序不变大。
if [[ -n "${MW_SYMBOLS:-}" && "${MW_WIN_CROSS:-}" != 1 ]]; then
    source tools/release/symbols.sh
    symbols_env
fi

# macOS 只出 Apple 芯片版，运行器本身就是这个架构。MW_WIN_CROSS=1 时在 Linux 上编 Windows 版
# （环境由 win_cross.sh 准备），编出来的程序这里跑不了，冒烟和服务端验收挪到 Windows 打包任务里。
native() {
    local workspace="$1" name="$2" target="$3"
    shift 3
    if [[ "${MW_WIN_CROSS:-}" == 1 ]]; then
        (cd "$workspace" && cargo build --release --locked "$@" --target x86_64-pc-windows-gnu)
        binary="$target/x86_64-pc-windows-gnu/release/$name.exe"
        # 带 lib 前缀的动态库玩家电脑上没有，链接漏了静态库要在这里拦住。
        if x86_64-w64-mingw32-objdump -p "$binary" | grep "DLL Name: lib" >&2; then
            echo "$name.exe 依赖了不随系统提供的动态库" >&2
            exit 1
        fi
    else
        (cd "$workspace" && cargo build --release --locked "$@")
        binary="$target/release/$name"
        if [[ "$RUNNER_OS" == Windows ]]; then binary+=.exe; fi
        if [[ -n "${MW_SYMBOLS:-}" ]]; then symbols_split "$binary" "$name"; fi
    fi
}

case "${1:?缺少发版步骤}" in
test)
    # client 的工具链文件会安装该工作区声明的格式化和静态检查组件。
    cd client
    if [[ "$RUNNER_OS" != Windows ]]; then cargo fmt --all -- --check; fi
    cargo clippy --workspace --all-targets --locked -- -D warnings
    # Windows 运行器上多个离屏渲染器并行时测试进程会段错误，测试改为逐个运行。
    if [[ "$RUNNER_OS" == Windows ]]; then export RUST_TEST_THREADS=1; fi
    cargo test --workspace --locked --release
    ;;
client)
    if [[ -n "${PGO_CLIENT:-}" ]]; then export RUSTFLAGS="-Cprofile-use=$PGO_CLIENT"; fi
    # 时间线录制默认不编译，只有滚动版的工作流会打开。
    trace=()
    if [[ "${MW_TRACE:-}" == 1 ]]; then trace=(--features trace); fi
    native client mw-game client/target -p mw-desktop ${trace[@]+"${trace[@]}"}
    if [[ "${MW_WIN_CROSS:-}" != 1 ]]; then bash tools/release/smoke.sh "$binary"; fi
    echo "EXE=$binary" >> "$MW_OUTPUT"
    ;;
inspector)
    # 引擎调试器窗口，只随滚动版。
    native client mw-inspector client/target -p mw-inspector
    echo "INSPECTOR=$binary" >> "$MW_OUTPUT"
    ;;
agent)
    # 无头代理宿主，只随滚动版。
    native client mw-agent client/target -p mw-agent
    echo "AGENT=$binary" >> "$MW_OUTPUT"
    ;;
server)
    if [[ -n "${PGO_SERVER:-}" ]]; then export RUSTFLAGS="-Cprofile-use=$PGO_SERVER"; fi
    native network mw-network network/target
    if [[ "${MW_WIN_CROSS:-}" != 1 ]]; then bash tools/verify_server.sh "$binary"; fi
    echo "SRV=$binary" >> "$MW_OUTPUT"
    ;;
mcp)
    # 服务端与辅助工具使用相同的根工具链。能复用时由编译器按指纹复用依赖。
    native . mw-mcp network/target -p mw-mcp --target-dir network/target
    echo "MCP=$binary" >> "$MW_OUTPUT"
    ;;
relay)
    # 联机中继与打洞服务，与服务端共用根工具链。
    native . mw-relayd network/target -p mw-relayd --target-dir network/target
    echo "RELAY=$binary" >> "$MW_OUTPUT"
    ;;
symbolize)
    # 崩溃报告还原工具，随符号包归档，不进玩家的包。
    native . mw-symbolize network/target -p mw-symbolize --target-dir network/target
    echo "SYMBOLIZE=$binary" >> "$MW_OUTPUT"
    ;;
*) echo "未知发版步骤 $1" >&2; exit 1 ;;
esac
