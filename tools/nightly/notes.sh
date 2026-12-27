#!/usr/bin/env bash
# 从仓库根目录生成滚动版草稿说明，参数是要发布的提交。
set -euo pipefail
{
  printf '**3afa7138 及更早版本建的世界在这一版打不开**（存档文件不会改动，要玩旧世界请保留旧版）。开服机和客户端要一起换。\n\n'
  printf '滚动测试版，每日自动更新，**不稳定**。\n\n'
  echo "- 提交：${1:?缺少提交号}"
  echo "- 构建时间：$(date -u '+%Y-%m-%d %H:%M') UTC"
  echo "- macOS 包在发布后单独编译补传；列表里暂时没有 macOS 文件，就是还没拿到构建机器。"
  echo
  echo "请整包解压到新的空文件夹，不要只换 exe：新程序配旧的 assets 文件夹会缺画面。"
  echo "玩游戏下载 mw-nightly 包运行 mw-game；只开服下载 mw-server 包，说明在包里。开服机和客户端请用同一版一起更新，新旧版本不能混着联机。"
  echo
  echo "最近提交："
  git log -n 15 --pretty='- %h %s' -- client crates apps assets network
} > notes.md
