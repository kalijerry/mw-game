# 复核与串行合入规范

站点（Coordinator）在骑手交单后，按本规范启动**独立复核员（`rev-<PR号>`）**做只读复核，通过后跟进 CI 并**串行合入**。

> 返回主流程：[SKILL.md](../SKILL.md) · 协作约定：[collaboration.md](../../../../docs/guides/collaboration.md) · [CONTRIBUTING.md](../../../../CONTRIBUTING.md)

---

## 一、独立复核员 Brief 模板（`rev-<PR号>`）

调用 `swarm(action="add", name="rev-<PR号>", workspace="inherit", brief=...)`（只读，不改业务代码、不提交、不合入）：

```text
你是众包站点独立复核员 rev-<PR号>，负责只读复核 PR #<PR号>（对应 Issue #<Issue号>）。
目标提交 SHA：<骑手交单的 SHA>

复核步骤：
1. 读取 Issue 与 PR 信息：
   gh issue view <Issue号>
   gh pr view <PR号> --json number,title,body,headRefName,headRefOid,baseRefName,files
   gh pr diff <PR号>
2. 核对提交 SHA 与骑手交单是否一致；若 PR 已更新，以最新 headRefOid 为准并写明。
3. 逐项独立核查（不得直接轻信骑手自述）：
   - 独立命名：检查标题、正文、改动代码、注释、测试、示例是否引入第三方游戏/品牌/商标或外部项目链接；用 python3 -B tools/check_names.py --stdin 抽查 PR 标题与正文草稿。
   - 验收对齐：改动是否完整覆盖 Issue 验收条件；正文是否包含 Closes #<Issue号>（或部分交付 Refs #<Issue号> 并说明剩余范围）。
   - 规模与边界：新增/改动源文件是否均 <= 300 行、<= 24 KiB（LF）；是否越界依赖或未登记新包/直接依赖；规则库是否误用墙钟/自建线程。
   - 行为与测试：逻辑是否有边界缺陷、竞态、状态不守恒；是否补齐回归测试；若修改验收基准数据，是否有独立推导而非从实现反填。
   - 作用域干净：无无关改动、无调试残留、无构建产物或台账文件。
4. 如需复现，仅允许只读检查命令（如 git diff / grep / 查看文件内容）；不要在主工作区切换分支、修改文件或运行会写入主工作区的操作。
5. 按下方固定格式在看板 @coordinator 汇报。

回报格式：
@coordinator [复核] PR #<PR号> @ <实际复核的 SHA> → PASS | BLOCKED
- 阻塞项：<PASS 时写「无」；BLOCKED 时逐条列出「文件:位置 · 问题 · 最小修复建议」>
- 非阻塞建议：<无 / 简要列出，不阻断自动合入>
- 核查摘要：<命名 / 验收 / 规模边界 / 测试与数据独立性 各一句结论>
```

> 站点处理完复核结论（无论是 `PASS` 还是转交返工/`SPECIAL`）后，立即 `swarm(action="kill", name="rev-<PR号>")` 释放资源。

---

## 二、自动返工策略

| 触发源 | 自动处理 | 上限与升级 |
| :--- | :--- | :--- |
| 复核 `BLOCKED` | 台账 `--inc-retry` 记为 `REWORK`，看板 `@rider-<Issue号>` 附上全部阻塞项返工 | 超过 3 轮转 `SPECIAL` 并向用户汇报 |
| CI `FAILED` | 读取失败检查项日志摘要，台账 `--inc-retry` 记为 `REWORK`，`@rider-<Issue号>` 修复重推 | 超过 3 轮转 `SPECIAL` 并向用户汇报 |
| 与 `origin/main` `CONFLICT` | 台账 `--inc-retry` 记为 `REWORK`，`@rider-<Issue号>` 执行 `git fetch origin main && git merge origin/main` 解决冲突（不强推、不变基）并重跑校验 | 超过 3 轮转 `SPECIAL` 并向用户汇报 |
| 返工后重新交单 | 站点重新启动新的 `rev-<PR号>` 对新 SHA 做独立复核（聚焦阻塞项修复与无新回归） | — |

---

## 三、串行合入流程

主会话在同一时刻**只合入一个 PR**，避免并发争抢 `target/premerge` 与主干状态。

### 1. 有 `tools/premerge.py` 的仓库（如 `mw-game`）

> **红线**：严禁在骑手/隔离或旧分支 worktree 内直接运行相对路径 `tools/premerge.py`（旧分支缺少 `premerge_lock.py`，会绕过 `.git/premerge.lock` 并发重跑与冷编译）。所有合入一律通过 [station_merge.py](../scripts/station_merge.py) 自动锁定主仓最新版入口执行。

1. 先确认复核为 `PASS` 且 `station_queue.py pr-status <PR号>` 为 `GREEN`。
2. 探测合入通道（锁态与活跃 `premerge.py` 进程）：
   ```bash
   python3 -B .agents/skills/zhongbao/scripts/station_merge.py status
   ```
3. 通过主仓队列锁入口非阻塞合入（自动走 `.git/premerge.lock` 并默认注入 `PREMERGE_CARGO_JOBS=10`）：
   ```bash
   python3 -B .agents/skills/zhongbao/scripts/station_merge.py merge <PR号> --no-wait
   ```
4. 按退出码处置：

| 退出码 | 含义 | 站点动作 |
| :---: | :--- | :--- |
| `0` | 合并检查通过并已完成 squash 合入 | 核验 PR 状态与合并 SHA、Issue 关闭状态；台账记 `MERGED`；`kill` 骑手；立即回 Step 1 补派下一单 |
| `1` | 与最新主干合起来编译/结构/检查有问题 | 台账 `--inc-retry` 记 `REWORK`，把错误摘要 `@rider-<Issue号>` 修复重推；超过 3 轮转 `SPECIAL` |
| `2` | 当前不能合（冲突、检查未全绿、PR 已关） | 先查 `pr-status`：冲突则 `@rider-<Issue号>` 合并 `origin/main`；检查未完成则设 `WAITING_CI` 定时巡检；检查失败则返工；PR 已关则核实并回收 |
| `3` | 主干自身损坏（编译不过） | **立即暂停全局自动合入**（`config --paused true`），向用户告警并附上工具输出，等待主干修复 |
| `75` | 合入通道忙（锁被占或检测到外部绕锁进程） | **绝不叠跑**：保持该单 `READY_MERGE`，严禁切回旧 worktree 跑旧 `premerge.py`；继续处理其他复核/补派或挂 `120s` 定时巡检后重试 |

> 绝对禁止绕过 `tools/premerge.py` 或强合未通过检查的 PR。

### 2. 无 `tools/premerge.py` 的通用仓库

1. 确认复核为 `PASS` 且 `station_queue.py pr-status <PR号>` 为 `GREEN`（无未完成/失败检查且无冲突）。
2. 执行 `gh pr merge <PR号> --squash --delete-branch`。
3. 核验 PR 状态为 `MERGED`、记录合并 SHA 与 Issue 状态，更新台账并 `kill` 骑手，立即补派下一单。

---

## 四、合入后核验与战报格式

```bash
gh pr view <PR号> --json state,mergedAt,mergeCommit,url
gh issue view <Issue号> --json state,closedAt,url
```

在回复中输出简洁战报（多单时可合并为表格）：

```text
已合入 PR #<PR号>（Closes #<Issue号>）· 合并提交 <SHA前10位> · Issue 状态：CLOSED
当前站点：在跑 <running>/<max_riders> · 特殊处理挂起 <special> · 累计完单 <merged>
```
