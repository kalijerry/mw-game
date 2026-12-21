# 性能基准：前后对比、规模曲线与内存斜率

## 做性能优化时怎么用

在自己的分支上跑一条命令，把打印出的表贴进 PR：

```bash
python3 -B tools/compare_bench.py --base origin/main                              # 全部场景
python3 -B tools/compare_bench.py --base origin/main --only machines_trunk        # 只测相关场景，几分钟
python3 -B tools/compare_bench.py --base origin/main --only machines_trunk --full # 追加更高规模档
```

脚本在独立工作树里构建基线，与当前工作区（含未提交改动）在同一台机器、同一个核上交替测量。退出码 0 表示没有退化，1 表示有退化。产物在 `target/bench-compare/`：`report.md` 和 `compare.json`（`mw-game/bench-compare/v1`）。

测量时不要在同一台机器上跑编译或别的基准。没有安静的机器时，在 Actions 页面手动运行“性能基准定时运行”，选自己的分支，“对照”填 `main`。

基线默认换上当前版本的场景源码，两侧只差生产代码，所以新加的场景也能测旧版本。旧版本接口不同而编译失败时，加 `--base-scenes` 改用它自己的场景。

## 方法

- **固定工作量**。种子固定为 42，每刻 50 ms 游戏时间，预热 40 刻，采样 400 刻（`save_world` 为 120 刻）。刻数不随墙钟调整。末状态摘要在各轮、计时与计数两遍之间必须一致，否则直接报错。取摘要和建场景不计入耗时。
- **绑核**。Linux 上用 `taskset` 绑到编号最大的可用核，并核对进程实际允许的核。没有 `taskset` 时不绑，报告注明原因。`--pin 0-3` 供多线程场景用，`--pin off` 关闭。
- **多轮**。每侧默认启动 5 次，按 ABBA 次序交替，抵消机器缓慢变快变慢。
- **去噪**。第 i 刻在各轮的工作量完全相同，所以逐刻取各轮最小值，再从这条曲线取均值、P50 与 P99。外部干扰只会让某一刻变慢，取最小值能去掉它，场景自身的尖峰每轮都在，会保留。
- **只展示不判定的数**。原始 P99、原始 P999、最大值、抖动（各刻相对该刻中位数的绝对偏差的中位数）取自全部原始样本，受机器干扰大。P999 至少要 1000 个样本。

## 判定规则

| 指标 | 变化下限 | 绝对下限 | 是否检验显著性 |
| --- | --- | --- | --- |
| 分配次数 | 1% | 每刻 1 次 | 否，是确定量 |
| 均值、P50 | 5% | 2 µs | 是 |
| P99 | 10% | 2 µs | 是 |

耗时超过下限后做置换检验：把两侧各轮打乱重分，只有实测的分法几乎是最极端的（p ≤ 0.05），才算显著。显著的场景自动另起一批进程重测，两批方向一致才判“退化”或“变快”，其余标“不确定”。分配次数优先于耗时。备注栏出现“末状态摘要不同”时，耗时变化里含规则或存档格式的变化。

## 判定器自检

`python3 -B tools/compare_bench.py --self-check` 约十秒。它用一段合成负载原样重跑一次，再分别注入三种已知退化：多做三成工作、线性改平方、每刻多一次分配。原样必须不报退化，三种退化必须都被抓出，否则退出码为 2。自检与正常门禁分开，夜间运行先跑自检。统计与判定规则另有 `tools/test_bench_stats.py`。

## 规模曲线

只看当前版本用 `python3 -B tools/run_scale_bench.py [--full]`，产物在 `target/scale-bench/`：`scale-curve.json`（`mw-game/scale-curve/v2`）、`scale-slope.json`、`report.md`、`mem-slope.jsonl`。

| 子系统 | 单位 | 默认三档 | 示例 |
| --- | --- | --- | --- |
| `machines_star` | 机器台数 | 1k / 10k / 100k | `apps/mw-headless/examples/scale_curve.rs` |
| `machines_trunk` | 机器台数 | 100 / 500 / 2k（`--full` 到 8k） | 同上 |
| `logistics_links`、`logistics_command`、`save_world` | 物流链路数 | 1k / 10k / 100k | 同上 |
| `storage_cabinets` | 储能柜数 | 1k / 5k / 20k（`--full` 到 50k） | 同上 |
| `network_publish` | 生物数 | 1k / 10k / 40k | `network/examples/publish_curve.rs` |

- 安全上限写在报告的 `cap_note`：长干线和储能柜的布置随规模明显变慢，网络单帧有体积上限。
- `tools/check_scale_slope.py` 给出分配次数和耗时的分段斜率（低段 `s_low`、高段 `s_high`）与曲率 `Δs`。1 表示线性，2 表示平方。默认只报告；加 `--fail-above` 才失败。
- v2 的耗时与分配次数按 50 ms 一刻计，且不含取摘要的开销，不能与 v1 的数字直接比较。
- 尚未覆盖：管道与流体、熔炉、井、多方块。它们需要世界内容注册，另行补档。

## 新增场景

1. 在 `scale_curve.rs` 的 `CASES` 加一行：名称、单位、档位、采样刻数、`build`、`step`、`digest`。
2. `step` 只推进一刻，`digest` 返回能反映全部产出的摘要。随机数只用 `tick::SEED`。
3. 确认场景在“预热 + 采样”刻内一直有活干，不会缺料停工。
4. 需要别的工作区或多线程时，单独写一个示例，用 `scale_curve/tick.rs` 输出 `mw-game/scale-samples/v1`，再在 `tools/bench_exec.py` 的 `SUITES` 登记。必须支持的参数见该文件开头。

## 内存斜率短测

固定游戏刻预算（2000 刻预热 + 12000 刻测量），每 500 刻采样 `CountingAlloc` 的存活字节净变化，最小二乘拟合每千刻斜率。斜率超过 16 KiB 且 r² 不低于 0.8 判为上涨。`VmRSS` 只作辅助读数。

- 正常门禁（应平稳）：运行中的物流世界、目录存档写入、联机发布帧和接收端区块修订链（沿漫游路径并淘汰）、客户端被动生物在默认关闭捕获与开启后周期 `drain_actor_deltas()` 两种配置。
- 检测器自检（负样例，应报上涨）：合成只增探针、不淘汰的接收端、开启捕获且不 drain。只验证检测器本身，不作为正常门禁。
- 示例：`apps/mw-headless/examples/mem_slope.rs`、`network/examples/mem_slope.rs`、`client/play/examples/mem_slope.rs`。三处各带一份内容相同的 `scale_curve/alloc.rs` 与 `slope.rs`，`tools/test_check_scale_slope.py` 核对一致。

## 定时运行

工作流 `perf-nightly.yml` 每天运行一次，依次跑自检、与基线对比、内存斜率，有退化则任务失败。报告打印在日志里，并作为产物 `scale-bench` 保留 30 天。手动运行可勾选满档、指定对照。

基线是 `tools/perf-baseline.json` 里的一个提交，不是一组耗时数字。共享机器的处理器型号每次可能不同，存下来的耗时不可比，所以每次都在同一台机器上重建基线再测。确认接受一次变慢，或优化合入后要守住新水平时，把 `commit` 换成 `main` 上的新提交并写明 `reason`。
