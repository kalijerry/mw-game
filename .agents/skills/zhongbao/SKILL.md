---
name: zhongbao
description: >-
  众包（zhongbao）站点多骑手自动派单调度 Skill：以 Swarm 共享看板作为众包站点，
  持续扫描仓库 Issue/PR @提及与未认领 Issue 订单，按分级策略响应 @提及并通过多名
  隔离工作副本骑手并行接单开发、独立复核、自动跟进 CI 与串行合入，除显式标明或触发
  特殊处理的订单外一律自动往下走并循环派发下一单。
  当用户提到“众包”“开站派单”“自动接单跑 Issue”“多骑手并发跑单”“检查 @我”或要求持续调度处理仓库 Issue 时使用。
---

# 众包站点 · Issue 自动派单调度

把仓库的未认领 Issue 当作**订单**，主会话担任**众包站点（Coordinator）**，通过 Swarm 共享看板持续调度多名**骑手（Worker）**并行接单开发、**独立复核员（Reviewer）**只读复核、自动跟进 CI 并串行合入，完单立即回收工作区并补派下一单。

> **默认原则**：除非用户明确指定或订单命中下方「特殊处理」例外清单，所有订单一律**全自动往下走**（扫描 → 防抢单认领 → 派单开发 → 提 PR → 独立复核 → 自动返工/同步主干 → CI 全绿 → 串行合入 → 回收补派），无需每一步停下等人工确认。

---

## 核心架构与显式工具授权

当用户激活本 Skill 启动众包站点时，显式授权并要求主会话使用以下工具：

1. **`swarm` 工具**（`title`、`status`、`add`、`kill`、`model`）：维护 Swarm 共享看板、派发骑手与复核员、回收已完单工作区。若当前会话已有活跃 Swarm 且 `swarm_pane` Skill 可用，按其要求同步更新 Swarm Overview 面板。
2. **`schedule` 工具**：在等待 CI 或无单待命时设置异步定时巡检（`TimerCondition="any"`），**禁止**使用 shell `sleep` 轮询。
3. **配套脚本与规范**：
   - 订单队列与检查工具：[station_queue.py](./scripts/station_queue.py)
   - @提及四源扫描与安全回复工具：[station_mentions.py](./scripts/station_mentions.py)
   - 站点合入门禁封装：[station_merge.py](./scripts/station_merge.py)
   - 站点台账工具：[station_board.py](./scripts/station_board.py)
   - @提及分级响应规范：[mentions.md](./references/mentions.md)
   - 骑手接单规范：[rider-brief.md](./references/rider-brief.md)
   - 复核与合入规范：[review-and-merge.md](./references/review-and-merge.md)
   - 仓库约定：[AGENTS.md](../../../AGENTS.md)、[CONTRIBUTING.md](../../../CONTRIBUTING.md)、[collaboration.md](../../../docs/guides/collaboration.md)

### 角色分工与命名

| 角色 | 命名 | 工作区 | 职责边界 |
| :--- | :--- | :--- | :--- |
| 站点（Coordinator） | 主会话 | 主工作区（保持干净 `main`） | 收单扫描、防抢单认领、派单、安排复核、盯 CI、**串行执行合入**、回收与补派。不在主工作区直接改业务代码 |
| 骑手（Worker） | `rider-<Issue号>` | `workspace="share"`（隔离工作副本） | 单次只专注一单；拉分支、编码、本地校验、推分支、提 PR；同单返工在原看板 `@rider-<Issue号>` 保留上下文修复；**禁止自行合并 PR** |
| 独立复核员（Reviewer） | `rev-<PR号>` | `workspace="inherit"`（只读） | 按验收条件、命名规则、源码规模与依赖边界独立复核，输出 `PASS` 或 `BLOCKED`；结论处理完毕后 `kill` |

- 默认并发骑手上限：`N = 3`（用户启动时可指定，运行中可动态增减）。
- 默认认领标签：`HOTXIANG`（若仓库尚无该标签，脚本先过命名检查再创建）。
- **站点台账位置**：固定放在会话 `<Artifact Directory Path>/scratch/zhongbao-state.json`，**绝不写入仓库目录**。

---

## 全自动调度主循环

### Step 0：开站初始化

1. 从用户指令解析：并发骑手数 `N`（默认 `3`）、认领标签（默认 `HOTXIANG`）、范围限制（可选）及显式指定的特殊处理 Issue / 标签。
2. 调用 `swarm(action="title", title="众包站点 · Issue 自动派单")`。
3. 确认主工作区处于干净的 `main` 分支（`git status -s` 无未提交改动）；若主工作区有脏改动，先告知用户并暂停开站，避免污染合入环境。
4. 初始化台账：
   ```bash
   python3 -B .agents/skills/zhongbao/scripts/station_board.py init \
     --state "<Artifact Directory Path>/scratch/zhongbao-state.json" \
     --max-riders <N> --claim-label HOTXIANG
   ```

### Step 1：先扫 `@我` 提及，再收单与过滤

#### Step 1.0：扫描并分级响应 `@我` 提及（高于普通新单）

每轮收单前先运行四源扫描（与独立定时巡检共用 `~/.gemini/antigravity/scratch/` 下的去重台账）：

```bash
python3 -B .agents/skills/zhongbao/scripts/station_mentions.py scan --format json
```

按 [mentions.md](./references/mentions.md) 处理 `pending_mentions` 与 `queued_mentions`：
- **Tier 1（明确 bug / 回归 / 返工 / 补测请求）**：已有在途骑手则直接 `@rider-<Issue>` 转交；无则优先插队派单（若父 Issue 标了 `blocked` 但要求先修独立回归项，则派单以 `Refs #<Issue号>` 提独立修复 PR，不误关父 Issue），并用 `station_mentions.py reply --status dispatched` 回复确认。
- **Tier 2（纯进度 / 分支 / 事实状态询问）**：核查分支、worktree、关联 PR 与站点台账后，仅按可核验事实用 `station_mentions.py reply --status replied` 回复。
- **Tier 3（需求拍板 / 架构决策 / 放弃认领权或改认领标签）**：严禁擅自答应或改动标签；立即 `station_mentions.py ack --status escalated` 并整理事实与建议回复草稿高优上报用户。
- **Tier 0（纯知会 / 致谢）**：`station_mentions.py ack --status ignored`。

#### Step 1.1：收单与过滤

运行只读扫描脚本获取可派订单（按需追加 `--special-issue` / `--special-label`）：

```bash
python3 -B .agents/skills/zhongbao/scripts/station_queue.py scan \
  --claim-label HOTXIANG --format json
```

脚本自动完成以下过滤与分级：
- 严格跳过带有他人个人 ID 标签的 Issue（基于白名单判定，不硬编码第三方名字）；
- 跳过已指派给他人、已有非本站 Open PR、或标有 `overview` / `duplicate` / `invalid` / `wontfix` 的 Issue；
- 命中使用者指定清单或特殊标签（`blocked` / `question` / `needs-human` / `hold` / `decision` / `rfc` / `manual`）的订单归入 `special_handling`：台账记为 `SPECIAL` 并向用户简短通报，**不阻断其他普通订单**；
- 其余普通订单按「己方已认领待续跑 > `ci:urgent` > `prio:P0` > `ci:speed` > `ci:fix` > `prio:P1` > `bug` > `ready` > `handoff` > `prio:P2` > 默认 > Issue 号升序」排入 `ready_orders`。

### Step 2：认领与派单

计算空位数 = `max_riders - 当前在跑骑手数`（状态为 `ASSIGNED` / `DEVELOPING` / `REWORK` / `REVIEWING` / `WAITING_CI` / `READY_MERGE` 均计入占槽，站点暂停派新单时跳过）。对每个空位依次取队首普通单：

1. **二次防抢单校验并打认领标签**：
   ```bash
   python3 -B .agents/skills/zhongbao/scripts/station_queue.py claim <Issue号> \
     --label HOTXIANG --description "HOTXIANG 认领，避免重复开发"
   ```
   若退出码非 `0`（已被他人抢先认领/指派/已有 PR），跳过并取下一单。
2. **登记台账**：
   ```bash
   python3 -B .agents/skills/zhongbao/scripts/station_board.py assign \
     --state "<Artifact Directory Path>/scratch/zhongbao-state.json" \
     --issue <Issue号> --rider "rider-<Issue号>" --title "<Issue标题>"
   ```
3. **派单上岗**：按 [骑手接单规范](./references/rider-brief.md) 组装自包含 Brief，调用：
   ```text
   swarm(action="add", name="rider-<Issue号>", workspace="share", brief="<组装后的 Brief>")
   ```

### Step 3：交单、复核与 CI 跟进

在看板收到消息或定时巡检唤醒时逐单推进：

1. **骑手上报 `[特殊处理]`**：
   - 台账更新为 `SPECIAL` 并记录原因；
   - 确认分支已推送（如有），向用户简短汇报卡点与所需决策；
   - 若该单不再自动推进且无在途返工，可 `kill` 对应 `rider-<Issue号>` 释放槽位并继续派其他单。
2. **骑手正常交单（附 PR 号、分支、提交 SHA 与验证摘要）**：
   - 台账更新为 `REVIEWING`，记录 `pr`、`sha` 与 `reviewer="rev-<PR号>"`；
   - 按 [复核与合入规范](./references/review-and-merge.md) 启动只读复核员：
     ```text
     swarm(action="add", name="rev-<PR号>", workspace="inherit", brief="<组装后的复核 Brief>")
     ```
3. **复核结论处理**：
   - **`BLOCKED`**：`--inc-retry` 累计返工次数；若 `retries <= 3`，台账改 `REWORK`，直接在看板 `@rider-<Issue号>` 列出阻塞项要求修复并重推，保留骑手上下文；若 `retries > 3`，转 `SPECIAL` 并汇报用户。无论哪种情况，处理完结论后 `kill` `rev-<PR号>`。
   - **`PASS`**：`kill` `rev-<PR号>`，立即运行：
     ```bash
     python3 -B .agents/skills/zhongbao/scripts/station_queue.py pr-status <PR号>
     ```
     - `GREEN` → 台账改 `READY_MERGE`，进入 Step 4。
     - `RUNNING` → 台账改 `WAITING_CI`，挂起异步定时巡检：
       `schedule(DurationSeconds=120, TimerCondition="any", Prompt="众包站点巡检：扫描 @我 新提及、检查 WAITING_CI PR 状态与新到订单")`
     - `FAILED` / `CONFLICT` → `--inc-retry`；若 `retries <= 3`，台账改 `REWORK`，在看板 `@rider-<Issue号>` 自动要求合入 `origin/main`（不强推、不变基）或修复 CI 失败项后重推；若 `retries > 3`，转 `SPECIAL` 并汇报用户。

### Step 4：串行合入与立即补派

**合入单通道 + 非阻塞调度策略**：同一时刻最多只挂 **1 个**合入任务，多单 `READY_MERGE` 严格逐个合入。**严禁在骑手/隔离 worktree 内直接运行 `tools/premerge.py`**（旧分支缺少队列锁会绕过 `.git/premerge.lock` 引发并发重跑与冷编译）：

1. 若仓库存在 [premerge.py](../../../tools/premerge.py)，合入前可先用 `station_merge.py status` 查看锁态与活跃进程，再统一执行：
   ```bash
   python3 -B .agents/skills/zhongbao/scripts/station_merge.py merge <PR号> --no-wait
   ```
   该入口会自动锁定主仓最新版 `tools/premerge.py`、走共享 `.git/premerge.lock`、复用主仓热缓存并以 `PREMERGE_CARGO_JOBS=10` 提速（若显式设置了 `CARGO_BUILD_JOBS` 则不覆盖）。
   - 若返回退出码 **`75`**（合入通道忙：锁被占用或检测到外部绕锁 `premerge.py` 进程）：保持该单 `READY_MERGE`，**不要叠跑，也严禁切回旧 worktree 跑旧 `premerge.py`**；继续推进其他复核/补派或挂 `120s` 巡检待通道空闲后重试。
   - 仅退出码 **`0`** 视为合入成功，**严禁绕过 `premerge.py` 或强合未通过检查的 PR**。退出码 `1` / `2` / `3` / `75` 完整处置见 [复核与合入规范](./references/review-and-merge.md)。
2. 若在无 `tools/premerge.py` 的通用仓库运行，先确认复核 `PASS` 且 `pr-status` 为 `GREEN`，再执行：
   ```bash
   gh pr merge <PR号> --squash --delete-branch
   ```
3. 核验 PR 状态（`MERGED`）、合并提交 SHA 与关联 Issue 关闭状态。
4. 台账更新为 `MERGED` 并记录合并 SHA；先确认骑手分支已推送合入，再调用 `swarm(action="kill", name="rider-<Issue号>")`（以及尚在的 `rev-<PR号>`）回收资源。
5. 输出一行简短战报（Issue、PR、合并 SHA、当前在跑数/已完单数），**立即回到 Step 1 扫描并补派下一单**。

### Step 5：持续巡检与动态指令

- 当所有槽位都在 `WAITING_CI` 或当前暂无可派普通单时，不要结束停摆也不要 shell 轮询；调用：
  ```text
  schedule(DurationSeconds=300, TimerCondition="any", Prompt="众包站点巡检：扫描 @我 新提及、新订单并复查在途 PR/CI")
  ```
  结束本轮等待系统唤醒，直至用户明确要求「停站」。
- 运行中随时响应用户的动态指令：
  - **加/减骑手**（如“加到 5 个骑手” / “减到 1 个”）：调用 `station_board.py config --max-riders <N>`，扩容时立即补派，缩容时不杀在途单、等完单自然回落。
  - **点名特殊处理**（如“#123 特殊处理”）：台账改 `SPECIAL`、向看板发通知暂停自动推进。
  - **处理待确认 `@提及`**（如“回复 #2827 同意接手” / “忽略某条提及”）：按用户拍板内容走 `station_mentions.py reply` 或 `ack` 闭环 `escalated` 条目。
  - **暂停派新单 / 恢复派单**：`station_board.py config --paused true|false`。
  - **查看板**：`station_board.py show --state ... --format table`。
  - **停站**：取消活跃巡检定时任务，汇总未完单状态并通知在途骑手推送当前进度，不丢失任何已提交代码。

---

## 「特殊处理」例外清单

**仅以下情况暂停自动推进并交由用户决策**，其余一律全自动往下走：

1. 用户显式指定的 Issue 号、标签，或中途点名暂停/特殊处理的订单；
2. 带有 `blocked`、`question`、`needs-human`、`hold`、`decision`、`rfc`、`manual` 标签的 Issue；
3. 需求存在明显歧义、缺少关键验收条件，或涉及需维护者拍板的核心架构/玩法/规则变更决策；
4. 同一订单连续返工超过 **3 轮** 仍未通过独立复核或 CI 检查；
5. `tools/premerge.py` 返回退出码 **`3`**（主干自身损坏）：暂停全局自动合入并立即向用户告警，待主干修复后恢复；
6. 缺少认证凭据、远端权限不足或不可恢复的环境故障；
7. `@提及` 命中 **Tier 3**（涉及需求拍板、核心规则/架构取舍，或对方询问放弃认领权/移除认领标签）：严禁擅自答应或改动标签，`ack --status escalated` 后高优上报用户确认。

---

## 运行红线

- **独立命名**：所有代码、文档、提交说明、PR 标题与正文、评论和台账文本均须遵守独立命名约定，发 PR 前过 `python3 -B tools/check_names.py --stdin`。
- **不强推、不变基**：同步主干冲突一律 `git fetch origin main && git merge origin/main` 并追加提交。
- **不绕过门禁**：有 `tools/premerge.py` 时合并必须统一走 `station_merge.py merge <PR号>`（严禁在旧/隔离 worktree 直接运行 `tools/premerge.py`）；任何检查未通过都不得强合。
- **不污染仓库**：台账 JSON 只放 `<Artifact Directory Path>/scratch/`，临时文件测完即删。
