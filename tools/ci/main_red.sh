#!/usr/bin/env bash
# 主干上合入后或每天定时跑的检查失败时，开一个 Issue 列出自上次通过以来合入的提交。
set -euo pipefail
repo="$REPO" sha="$SHA" name="$NAME" kind="$KIND"
workflow=$(gh api "repos/$repo/actions/runs/$RUN_ID" --jq .workflow_id)
run=$(gh api "repos/$repo/actions/runs/$RUN_ID" --jq .html_url)
good=$(gh api "repos/$repo/actions/workflows/$workflow/runs?branch=main&event=$kind&status=success&per_page=1" \
  --jq '.workflow_runs[0].head_sha // empty')
body=$(mktemp)
{
  echo "“$name”在主干 ${sha:0:9} 上失败：$run"
  echo
  if [[ -n "$good" ]]; then
    echo "上次通过是 ${good:0:9}，之后合入的提交（问题在其中）："
    gh api "repos/$repo/compare/$good...$sha" --jq '.commits[] | "- \(.sha[0:9]) \(.commit.message | split("\n")[0] | gsub("@"; "＠"))"'
  else
    echo "没找到上次通过的运行。"
  fi
} > "$body"
title="主干检查变红：$name"
number=$(gh issue list --repo "$repo" --state open --search "in:title \"$title\"" --json number,title \
  --jq "map(select(.title == \"$title\")) | .[0].number // empty")
if [[ -n "$number" ]]; then
  gh issue comment "$number" --repo "$repo" --body-file "$body"
else
  owner_type=$(gh api "repos/$repo" --jq .owner.type)
  assignee=()
  if [[ "$owner_type" == User ]]; then
    assignee=(--assignee "$OWNER")
  fi
  gh issue create --repo "$repo" --title "$title" --body-file "$body" "${assignee[@]}"
fi
