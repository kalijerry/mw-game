#!/usr/bin/env bash
# 检查工具、语言包、单文件规模、模块边界与文档链接。
set -euo pipefail
cd "$(dirname "$0")/../.."
python3 -B -m unittest discover -s tools
# 这几项只读检查相互独立，任一失败都让整步失败。
printf '%s\n' tools/check_structure.py tools/check_doc_links.py \
  tools/check_i18n.py tools/check_packs.py tools/check_fluid_balance.py \
  tools/check_retired_names.py | xargs -n 1 -P "$(nproc)" python3 -B
