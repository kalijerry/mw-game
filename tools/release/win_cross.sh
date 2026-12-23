#!/usr/bin/env bash
# 在 Linux 运行器上编 Windows 版：装交叉工具链，把后续步骤要用的环境变量追加进参数给的文件。
# 只给滚动版手动试用：勾选 windows_cross 才走这条路。默认仍在 Windows 上编，真机帧数证明不慢再考虑换。
set -euo pipefail
env_file="${1:?缺少环境变量文件}"
cd "$(dirname "${BASH_SOURCE[0]}")/../.."
sudo apt-get update
sudo apt-get install -y --no-install-recommends gcc-mingw-w64-x86-64-posix g++-mingw-w64-x86-64-posix nasm
for workspace in . client network; do
    (cd "$workspace" && rustup target add x86_64-pc-windows-gnu)
done
# 玩家电脑上没有 C++ 运行库的动态版。目录里只放静态版，链接器就只能用它。
lib="$HOME/cxx-static"
mkdir -p "$lib"
cp "$(x86_64-w64-mingw32-g++-posix -print-file-name=libstdc++.a)" "$lib/"
{
    echo "MW_WIN_CROSS=1"
    echo "CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER=x86_64-w64-mingw32-gcc-posix"
    echo "CARGO_TARGET_X86_64_PC_WINDOWS_GNU_RUSTFLAGS=-C target-feature=+crt-static -C link-arg=-static -L native=$lib"
    echo "CC_x86_64_pc_windows_gnu=x86_64-w64-mingw32-gcc-posix"
    echo "CXX_x86_64_pc_windows_gnu=x86_64-w64-mingw32-g++-posix"
    echo "AR_x86_64_pc_windows_gnu=x86_64-w64-mingw32-ar"
} >> "$env_file"
