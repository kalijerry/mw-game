# Issue / PR @提及感知与分级响应规范

众包站点与独立后台定时巡检共用 [station_mentions.py](../scripts/station_mentions.py) 和同一份持久化去重台账，确保别人 `@<自己>` 的消息无论是否处于开站状态、无论是否已在浏览器点开阅读、无论所在 Issue 是否标有 `blocked` 或已关闭，都能被稳定感知并按统一分级策略响应。

> 返回主流程：[SKILL.md](../SKILL.md) · 骑手规范：[rider-brief.md](./rider-brief.md)

---

## 一、四源扫描覆盖与去重台账

`station_mentions.py scan` 同时扫描以下 4 个远端接口来源（自动跳过自己发出的消息，排除围栏代码块与 Markdown 引用行里的 `@`，严格按登录名边界大小写不敏感匹配）：

1. **Issue / PR 评论**：`repos/{repo}/issues/comments`（键：`comment:<id>`）
2. **Issue / PR 正文**：`repos/{repo}/issues?state=all`（键：`body:<number>`）
3. **PR 行内代码评审评论**：`repos/{repo}/pulls/comments`（键：`review_comment:<id>`）
4. **PR 评审摘要正文**：通过 `repos/{repo}/notifications?all=true` 的 `mention` / `team_mention` 线程定位 PR 并拉取 `pulls/{num}/reviews`（键：`review:<id>`）

**去重规则与持久化路径**：
- 默认台账位于仓库外：`~/.gemini/antigravity/scratch/zhongbao-mentions-<owner>-<repo>.json`，绝不写入仓库目录。
- 若某条提及尚无本地台账记录，但自己在同一 Issue/PR 上已有创建晚于该提及的评论，默认归入 `already_replied`；若对方在自己回复后又再次 `@`，新评论仍会进入 `pending_mentions`。
- 众包站点开站巡检与独立定时 Automation 共用同一份台账，避免重复回复。

---

## 二、常用命令

```bash
# 1. 四源扫描（默认回看 72 小时，JSON 适合程序调度，table 适合人工阅读）
python3 -B .agents/skills/zhongbao/scripts/station_mentions.py scan --format json
python3 -B .agents/skills/zhongbao/scripts/station_mentions.py scan --format table

# 2. 安全回复（自动先过 tools/check_names.py --stdin，并防重复回复）
python3 -B .agents/skills/zhongbao/scripts/station_mentions.py reply comment:12345 \
  --issue 3214 --status queued --note "已加入优先队列" \
  --body "已看到回归反馈，已排入优先队列处理。"

# 3. 仅登记状态（不发评论：用于 escalated / ignored / dispatched / already_replied）
python3 -B .agents/skills/zhongbao/scripts/station_mentions.py ack comment:12345 \
  --issue 3214 --status escalated --note "涉及移交认领权，待用户确认"

# 4. 查看去重台账
python3 -B .agents/skills/zhongbao/scripts/station_mentions.py list --format table
```

---

## 三、四级自动响应策略

| 级别 | 判定特征 | 众包站点（开站中） | 独立定时巡检（未开站） |
| :--- | :--- | :--- | :--- |
| **Tier 1**：明确缺陷 / 回归 / 返工 / 补测请求 | 给出明确复现、测试代码或修复要求，不涉及架构拍板或交权 | 若该单已有在途骑手，直接看板 `@rider-<Issue>` 转交；若无，优先插队派单。若父 Issue 标了 `blocked` 但要求先修独立回归项，则派单以 `Refs #<Issue号>` 提独立 PR，不误关父 Issue。回复并 `reply --status dispatched` | 先回复「已看到，已加入优先队列」并 `reply --status queued`，在报告里高优提醒用户或等待下次开站接力 |
| **Tier 2**：纯进度 / 分支 / 事实状态询问 | 询问某分支/PR 是否在做、有无未推改动、是否已修等事实问题 | 核查 `git branch -a`、`git worktree list`、`gh pr list --state all` 与 `station_board.py show` 后，仅按可核验事实回复并 `reply --status replied` | 核查 `git branch -a`、`git worktree list`、`gh pr list --state all` 与 `git ls-remote` 后，仅按可核验事实回复并 `reply --status replied` |
| **Tier 3**：需求拍板 / 架构决策 / 放弃认领权 | 要求确认范围取舍、核心规则变更，或询问是否交出认领权/移除认领标签 | **严禁擅自答应或改标签**。立即 `ack --status escalated`，整理本地/远端事实与 1~2 份建议回复草稿上报用户 | **严禁擅自答应或改标签**。立即 `ack --status escalated`，整理事实与 1~2 份建议回复草稿高优上报用户 |
| **Tier 0**：纯知会 / 致谢 / 无需回复 | 单纯感谢、自动通知或确认无需后续动作 | `ack --status ignored` 并简记原因 | `ack --status ignored` 并简记原因 |

> 当 `pending_mentions` 里既有 Tier 1/2 也有 Tier 3 时，先处理可安全响应的条目，同时把全部 `escalated` 条目汇总给用户拍板；同一 Issue 有多条连续 `@提及` 时，以最新诉求为准合并核查，并逐条 `ack` 或 `reply` 更新台账避免残留。

---

## 四、安全红线

- **禁止绕过安全入口**：对外发评论必须走 `station_mentions.py reply`，确保经过 `tools/check_names.py --stdin` 命名检查与防重复锁；禁止直接裸调 `gh issue comment` 回复 `@提及`。
- **禁止擅自交权或拍板**：遇到询问“能不能让我们接手”“要不要删标签”“核心规则怎么改”时，一律按 Tier 3 上报用户，不得擅自同意、拒绝或增删认领标签。
- **不污染仓库**：去重台账只放 `~/.gemini/antigravity/scratch/`，临时草稿文件用完即删；测试时传 `--state <临时路径>` 或 `--dry-run`。
