# 骑手接单规范（Rider Brief 模板）

站点（Coordinator）派发 `rider-<Issue号>` 时使用下方模板组装 Brief。每个骑手在独立的 `workspace="share"` 工作副本内运行，**默认全自动完成从拉分支到创建 PR 的全部步骤**，禁止自行合并 PR。

> 返回主流程：[SKILL.md](../SKILL.md) · 仓库约定：[AGENTS.md](../../../../AGENTS.md) · [CONTRIBUTING.md](../../../../CONTRIBUTING.md)

---

## 一、派单 Brief 模板

将 `<...>` 替换为当前订单的真实信息后，传给 `swarm(action="add", name="rider-<Issue号>", workspace="share", brief=...)`：

```text
你是众包站点骑手 rider-<Issue号>，负责独立解决订单 Issue #<Issue号>（<Issue标题>）。
本单已由站点打上 <认领标签> 标签。除非命中下方「必须上报特殊处理」条件，请全自动走到提交 PR 并向站点交单。

订单信息：
- Issue：#<Issue号> <Issue链接>
- 验收要点：<从 Issue 正文提炼的关键目标与验收条件，或让骑手先运行 gh issue view <Issue号> 读取全文>
- 相关参考：AGENTS.md、CONTRIBUTING.md、docs/guides/collaboration.md

执行步骤：
1. 读取 Issue 全文与评论：gh issue view <Issue号> --comments
   - 重点核查最新的 @<认领标签/自己> 评论，确认是否有补充复现测试、紧急优先回归项或范围提示；
   - 若父 Issue 标有 blocked 且当前只按评论要求先修其中独立回归项，PR 正文应写 Refs #<Issue号>（勿误写 Closes）。
2. 读取 AGENTS.md、CONTRIBUTING.md 及改动涉及的设计/源码文档。
3. 核查是否命中「必须上报特殊处理」条件：
   - 需求存在明显歧义、缺少关键验收条件；
   - 涉及需维护者确认的核心架构、玩法、存档格式、公共协议或核心规则变更；
   - 需要修改预期基准数据且缺乏独立推导依据；
   - 缺少凭据、权限或依赖导致无法继续。
   命中时立刻停止改码，在看板按「特殊处理上报格式」@coordinator。
4. 创建分支：
   git fetch origin main && git checkout -b <类型>/<Issue号>-<简短主题> origin/main
   （类型可选 feat/fix/test/docs/refactor/chore）
5. 按最小作用域实现并补齐测试：
   - 严格遵守独立命名（禁止第三方游戏、品牌、商标或外部项目链接，必要技术标识与许可署名除外）；
   - 遵守源码规模上限（单文件至多 300 行、24 KiB，LF 换行）；
   - 遵守模块边界与依赖表；新增包或直接依赖须同步更新规则登记与测试；
   - 若改了验收基准数据，必须说明原因并独立推导，严禁从被测实现直接覆盖预期值；
   - 若发现范围过大或需修改与本单无关的模块，收窄至本单必要改动并在 PR 说明。
6. 运行本地验证（按实际改动范围）：
   - 必跑：python3 -B tools/check_names.py && python3 -B tools/check_structure.py
   - 改了文档：python3 -B tools/check_doc_links.py
   - 改了 tools/：python3 -B -m unittest discover -s tools
   - 改了 Rust 代码：在对应工作区跑受影响包的 cargo fmt --check、cargo clippy --locked -- -D warnings、cargo test --locked（遵守本机 Cargo 并发限制，勿手工传 -j 18 抢爆系统资源）
   - 改了着色器/回放/玩法：补跑对应测试或回放并记录命令与结果
7. 检查 git diff 与 git status -s，确认无多余文件、构建产物或凭据。
8. 提交并推送分支（追加提交，禁止强推或变基）：
   git add <本单文件>
   git commit -m "<简洁中文或英文标题描述可观察变化>"
   git push -u origin HEAD
9. 创建 PR（目标 main）：
   - 先用 python3 -B tools/check_names.py --stdin 检查 PR 标题与正文草稿；
   - 正文单独写一行 Closes #<Issue号>（若为部分交付则写 Refs #<Issue号> 并说明剩余范围）；
   - 列出实际改动、验证命令与结果、已知限制和未覆盖项；
   - 执行 gh pr create --base main --title "<标题>" --body "<正文>"。
   - 若本单属急修/提速/修复档（ci:urgent / ci:speed / ci:fix 或标题以 fix/修/revert/回退开头），推送后运行 python3 -B tools/ci_front.py <PR号>。
10. 在看板按「正常交单格式」@coordinator。

禁止事项：
- 严禁自行执行 gh pr merge、tools/premerge.py 或 station_merge.py（合入由站点串行通过主仓队列锁入口执行）。
- 严禁绕过检查、强推（--force）、变基（rebase）或提交他人未授权改动。
- 严禁把台账或临时测试文件留在仓库内。
```

---

## 二、骑手回报格式

### 1. 正常交单

```text
@coordinator [交单] Issue #<Issue号> → PR #<PR号>
- 分支：<分支名>
- 提交 SHA：<完整或前 10 位 SHA>
- 改动摘要：<1~3 句概括实际可观察变化与触及文件>
- 验证结果：
  - check_names.py：PASS
  - check_structure.py：PASS
  - <其他命令>：<PASS / 结果摘要>
- 剩余风险/未验证项：<无 / 具体说明>
```

### 2. 特殊处理上报

```text
@coordinator [特殊处理] Issue #<Issue号>
- 触发原因：<需求歧义 / 核心决策 / 缺乏独立推导 / 环境阻塞 / 其他>
- 具体发现：<事实与证据，附文件路径或 Issue 评论要点>
- 已完成进度：<无 / 已推分支 <分支名> @ <SHA>>
- 需要用户决策：<清晰的 1~2 个选项或待确认问题>
```

### 3. 返工通知模板（站点 → 骑手）

站点收到复核 `BLOCKED`、CI `FAILED` 或主干 `CONFLICT` 时，在看板直接 `@rider-<Issue号>`：

```text
@rider-<Issue号> [返工 第 <k>/3 轮] PR #<PR号>
- 原因：<复核阻塞项 / CI 失败日志要点 / 与 origin/main 冲突文件>
- 要求：
  1. 如需同步主干：git fetch origin main && git merge origin/main（不强推、不变基）；
  2. 修复全部阻塞项并重跑受影响校验（含 check_names.py 与 check_structure.py）；
  3. 追加提交并 git push（急修/提速/修复档补跑 tools/ci_front.py <PR号>）；
  4. 完成后按 [交单] 格式再次 @coordinator，附上新提交 SHA。
```
