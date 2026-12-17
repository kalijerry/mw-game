# 在 mw-game 中使用 Codex 和 Claude Code

**协作指南 v0.2**　[Git 协作约定](../CONTRIBUTING.md) · [项目首页](../README.md) · [架构草案](0001-industrial-simulation.md)

## 本轮交接

[Issue #1](https://github.com/kalijerry/mw-game/issues/1) 跟踪 M0。Codex 在 `feat/1-m0-order-replay` 提交实现，Claude Code 用这个分支向 `main` 发起评审，维护者决定是否合并。两边通过 Issue、提交和 PR 交换信息，后续任务的角色可以互换。

第一轮草案中的 5 个场景、27 个检查点保留了原有数量和完工时刻。v0.2 新增在线交期、冲压进度、供电状态、同一毫秒指令顺序、重复断电以及冲压结束后断电。共有 9 个场景、57 个检查点。新增的测试数据仍需独立互审。

## 共享一份规则

根目录 [AGENTS.md](../AGENTS.md) 保存短小的项目约定。[CLAUDE.md](../CLAUDE.md) 只包含一行 `@AGENTS.md`，避免人工同步两份规则。项目采用这个写法以兼容需要显式导入的 Claude Code 会话。两边都从项目根目录启动，在第一次修改前检查是否读到了相同的规则。

[Codex 的项目指令查找规则](https://developers.openai.com/codex/guides/agents-md/)会考虑仓库根目录到当前目录的指令文件。[Claude Code 的项目指令文档](https://code.claude.com/docs/en/memory#agents-md)说明了直接读取和显式导入的条件。共享文件只传递约定，无法自动同步分支、聊天记录、授权或任务进度。

## 可直接交给另一方的评审任务

> 查看 Issue #1，核对远端分支 `feat/1-m0-order-replay` 的最新提交。先查询源分支是否已有指向 `main` 的 PR。有则沿用，没有就从现有分支创建一份 PR，标题为 `feat(simulator): 实现 M0 工业订单回放与交期核验`，正文单独写一行 `Closes #1`。不要直接合并。
>
> 只读评审 mw-game v0.2 的 M0 实现。先读 RFC 0001 第 2、5 节，不参考 expected，独立推导同毫秒开关顺序和第 305 秒暂停的交期。再检查 mw-industry 是否可能提前看到复电时间，检查每个检查点的数量守恒、停电期间的在制品和重复推进。将冲压改得比装配慢，独立构造小订单核对预测。复跑 README 的三项检查和全部验收。用临时副本改错一次 eta_ms，确认非零退出并定位首个差异。仅报告复现步骤、文件位置、实际结果、风险及未覆盖边界，不改工程或预期值。

## 实现方收到评审后

先用最小反例复现，再判断发生偏差的是规则、实现还是预期数据。先提交可复现的失败测试，再修复对应模块。没有独立推导时保留原始验收数据。

## 需要同时开发时

共同使用的类型和验收数据合入主分支后，再拆分并行任务。两个任务从同一个提交出发，各用一个分支和独立目录。在同一台开发机上可以用 [Git worktree](https://git-scm.com/docs/git-worktree) 建立两个检出目录。下面以两个假设的独立 Issue 为例，本地 `main` 已经包含共同基线。同一任务的实现与审查直接使用已有分支。

```bash
git rev-parse main
git worktree add -b feat/12-order-replay ../mw-order-replay main
git worktree add -b test/13-order-checks ../mw-order-checks main
git worktree list
```

如果两个工具在不同机器或云端运行，分别检出同一提交即可。未提交的修改不会出现在另一个工作目录。评审方应检出交接的提交，或使用明确交付的补丁。

| 一轮任务的示例 | 可以写入 | 本轮只读 |
| --- | --- | --- |
| Codex 实现事件推进 | `crates/mw-industry/src/` | 公开类型、验收文件、对方测试 |
| Claude Code 独立写黑盒测试 | `crates/mw-industry/tests/` | 实现代码、验收文件 |
| 当轮集成人 | 根清单、锁文件、跨模块接口 | 先对照双方改动再调整 |

任务若需要同一接口，先单独确定接口和示例，再继续并行。每次合并后在合并结果上重跑测试。评审意见记录在对应 PR 中，附上本次复核的提交 SHA。

## 每次交接只需要这些信息

```text
任务与本轮写入范围
Issue 与 PR 编号、基线提交 → 待评审提交
改动后的可观察行为
已运行的命令和结果
未覆盖的边界与需要对方判断的问题
```

## 共同验收入口

运行[首页](../README.md)的本地检查和订单回放。两个工具都应核对程序退出码、汇总结果和实际运行的文件版本。若已修改外部测试数据，请显式传入文件路径，避免旧二进制使用编译时内置的样例。
