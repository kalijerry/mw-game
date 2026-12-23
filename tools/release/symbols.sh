#!/usr/bin/env bash
# 把行号信息从发版程序里分出来，存进 MW_SYMBOLS 目录；发给玩家的程序不变大。
#   source symbols.sh; symbols_env           编译前设置发版档位（只加行号表，不改优化）
#   symbols_split <可执行文件> <名字>         编译后分离；名字如 mw-game
#   symbols.sh verify <产物清单>              编出还原工具，让客户端故意崩溃一次，要求能还原到源码行
# Windows 上行号在链接器另写的 PDB 里，程序本身只记它的编号和文件名。
# 交叉编译（MinGW）没有 PDB，不归档。

symbols_env() {
    export CARGO_PROFILE_RELEASE_DEBUG=line-tables-only
    export CARGO_PROFILE_RELEASE_STRIP=none
    if [[ "${RUNNER_OS:-}" == macOS ]]; then export CARGO_PROFILE_RELEASE_SPLIT_DEBUGINFO=packed; fi
}

symbols_split() {
    local binary="$1" name="$2" dir pdb dwarf
    dir="$(dirname "$binary")"
    mkdir -p "$MW_SYMBOLS"
    case "${RUNNER_OS:?}" in
    Windows)
        pdb="$dir/${name//-/_}.pdb"
        cp "$pdb" "$MW_SYMBOLS/"
        ;;
    macOS)
        dwarf=("$dir/$name.dSYM/Contents/Resources/DWARF/"*)
        cp -L "${dwarf[0]}" "$MW_SYMBOLS/$name.dwarf"
        # 和 strip = "debuginfo" 时编译器做的一样：只去调试信息，保留函数名。
        strip -S "$binary"
        ;;
    Linux)
        objcopy --only-keep-debug "$binary" "$MW_SYMBOLS/$name.debug"
        objcopy --strip-debug "$binary"
        ;;
    esac
}

symbols_check() {
    local binary="$1" tool="$2" work stack
    work="$(mktemp -d)"
    if MW_SAVE_DIR="$work" MW_CRASH_TEST=1 "$binary" --smoke; then
        echo "故意崩溃没有发生" >&2
        return 1
    fi
    local reports=("$work"/crashes/crash-*.txt)
    # 系统库没有归档符号，还原工具会以 2 退出，这里只看自己的帧。
    stack="$("$tool" --symbols "$MW_SYMBOLS" --source . --all "${reports[0]}" 2>&1 || true)"
    rm -rf "$work"
    printf '%s\n' "$stack"
    grep -E 'function=.*crash_test_if_requested.* file=crates/mw-telemetry/src/panic_report\.rs line=[0-9]+' <<<"$stack" >/dev/null ||
        { echo "崩溃报告没能还原到源码行" >&2; return 1; }
}

symbols_verify() {
    local built="$1" list game tool
    list="$(mktemp)"
    # 还原工具自己不需要归档符号。
    MW_SYMBOLS="" MW_OUTPUT="$list" bash tools/release/native.sh symbolize
    tool="$(sed -n 's/^SYMBOLIZE=//p' "$list")"
    game="$(sed -n 's/^EXE=//p' "$built")"
    cp "$tool" "$MW_SYMBOLS/"
    symbols_check "$PWD/$game" "$PWD/$tool" ||
        { echo "::error::崩溃报告没能还原到源码行"; return 1; }
}

if [[ "${BASH_SOURCE[0]}" == "$0" ]]; then
    set -euo pipefail
    cd "$(dirname "$0")/../.."
    [[ "${1:-}" == verify ]] || { echo "用法：symbols.sh verify <产物清单>" >&2; exit 1; }
    symbols_verify "${2:?缺少产物清单}"
fi
