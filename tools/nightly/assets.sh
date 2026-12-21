#!/usr/bin/env bash
# 打包时放进发布包的字体与开源库许可证全文。滚动版与正式版共用。
#   assets.sh <发布包目录>
set -euo pipefail
d="${1:?用法：assets.sh <发布包目录>}"
cp -r assets/fonts "$d/assets/"
"$(command -v python3 || command -v python)" -B tools/gen_licenses.py "$d/第三方许可证.txt"
