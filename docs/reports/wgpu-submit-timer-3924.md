# wgpu 桌面端 `draw.submit` 与 `gpu.frame_ms` 复测报告（#3924）

- 关联任务：`#3924`（父单 `#4178`，`Refs #3638`）
- 前置修复：PR `#3951`（`193f3c85e`，已合入 `main`；本轮基于 `origin/main` `f96ff9236` 复测）
- 结论：
  1. `gpu.frame_ms` 恒为 `0.00 ms` 已由 `#3951` 修复，本轮 release 真机窗口与多组离屏复测均稳定回报正的 GPU 帧耗时，不再出现 `0.00 ms`。
  2. release 真实窗口 1228 帧下，`draw.submit` 平均 `0.452 ms`、最大 `3.032 ms`（占比 `4.1%`），未复现原报告（debug 构建 `6efc78211`）中的 `16.8–27.4 ms` / `81.7 ms` 尖峰。

## 1. 测试环境与口径

| 项目 | 实测值 |
| --- | --- |
| 设备 | `Apple M5 Max`（`18` 逻辑核，统一内存 `48 GB`） |
| 系统 | `macOS 27.3.1`（`aarch64`，内核 `27.3.0`） |
| 图形接口 | `wgpu`（`Metal 4 (Apple10)`，`MSAA 4`，`gpu_timestamps=true`，`multi_draw_indirect=true`） |
| 构建档位 | `release`（`CARGO_BUILD_JOBS=6 cargo build --release --locked --manifest-path client/Cargo.toml -p mw-desktop --bin mw-game`） |
| 基线提交 | `f96ff9236`（含 `#3951`） |
| 宿主机负载 | `load averages: 29–45`（测量期间本机仍有后台进程运行，非严格零负载；但即便在高负载下 `draw.submit` 尖峰仍未复现） |

> 历史残留核查：本机临时探针目录内旧的 `last-report.json`（Dec 24 07:36）记录会话版本为 `0.2.0 20261223-c47fc3d8`（早于 `#3951` 合入），因此仍保留 `gpu.frame_ms: 0.0`；但其 4096 帧 `draw.submit` 同样仅平均 `0.328 ms`、最大 `1.392 ms`。

## 2. 复测数据

### 2.1 `mw-graphics` 离屏时间戳集成测试（release）

命令：`CARGO_BUILD_JOBS=6 cargo test --release --locked --manifest-path client/Cargo.toml -p mw-graphics --test gpu_timer -- --nocapture`

- `offscreen wait_idle gpu_ms = Some(0.036292)`
- `offscreen pipelined gpu_ms = Some(0.145125)`
- 结果：`1 passed; 0 failed`（耗时 `0.53s`）

### 2.2 真实窗口实跑（`mw-game --backend=wgpu --agent --probe`，非 `wait_idle`）

使用隔离的 `MW_PROBE_DIR` 与 `MW_SAVE_DIR` 启动 release 窗口版，通过代理控制接口新建并进入世界，收集退出时生成的 `last-report.json`（`2560×1600`，`MSAA 4`，`AutoVsync`，内置基础档，已加载 `5733` 个区块、`2588` 份实时网格；采样期间 `load averages: 34.46 → 45.18`）：

- `gpu.frame_ms`：进世界后 8 秒 `2.502 ms`、9 秒 `2.333 ms`、退出报告 `2.871 ms`。
- 帧统计（`1228` 帧）：平均 `91.143 FPS`（1% 低帧 `3.836 FPS`，受退出帧 `save.close` 拉低），帧间隔 p50 `8.331 ms` / p95 `8.726 ms` / p99 `33.113 ms`；干活时间 p50 `8.33 ms` / p99 `10.39 ms` / 最大 `2709.08 ms`。
- 关键分段耗时：

| 分段 | 平均 ms | 最大 ms | 占比 |
| --- | ---: | ---: | ---: |
| `render` | 7.457 | 22.035 | 68.0% |
| `draw.acquire` | 6.851 | 21.331 | 62.4% |
| `save.close` | 2.200 | 2701.614 | 20.1% |
| `draw.submit` | 0.452 | 3.032 | 4.1% |
| `draw.scene` | 0.090 | 0.369 | 0.8% |
| `upload` | 0.042 | 26.199 | 0.4% |
| `draw.hud` | 0.038 | 0.693 | 0.3% |
| `draw.present` | 0.008 | 0.059 | 0.1% |

- 仅出现 2 次卡顿：第 `1` 帧（`busy 51.259 ms`，主因 `upload 26.199 ms`，`draw.submit 1.567 ms`）；第 `1228` 帧（`busy 2709.079 ms`，主因退出 `save.close 2701.614 ms`，`draw.submit 1.319 ms`）。

### 2.3 离屏固定机位基准（`--gpu-bench`）

基础档（`1920×1080`，`radius=9`，`2 轮 × 48 采样`，`load averages: 40.93`）：

| 机位 | GPU P50 ms | GPU P95 ms | GPU P99 ms | GPU 最大 ms | GPU 平均 ms | CPU P50 ms | CPU P99 ms | 区块数 | 绘制调用 |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 地表向北 | 0.07 | 1.07 | 1.33 | 1.33 | 0.24 | 0.47 | 37.46 | 229 | 2 |
| 高空俯视 | 0.12 | 0.78 | 0.80 | 0.80 | 0.19 | 0.43 | 0.74 | 110 | 2 |
| 移动路线 | 0.02 | 0.39 | 0.68 | 0.82 | 0.07 | 0.41 | 0.63 | 292 | 2 |

高档加光晕（`2560×1440`，`radius=9`，`2 轮 × 48 采样`）：

| 机位 | GPU P50 ms | GPU P95 ms | GPU P99 ms | GPU 最大 ms | GPU 平均 ms | CPU P50 ms | CPU P99 ms | 区块数 | 绘制调用 |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 地表向北 | 9.77 | 14.02 | 28.16 | 28.16 | 10.35 | 1.99 | 16.42 | 241 | 4 |
| 高空俯视 | 10.81 | 13.27 | 20.68 | 20.68 | 11.01 | 2.14 | 20.28 | 126 | 4 |
| 移动路线 | 10.71 | 15.40 | 22.73 | 41.92 | 11.20 | 2.18 | 42.32 | 304 | 4 |

高档移动路线中，重画阴影的 `46` 帧 GPU 中位 `11.67 ms` / 最大 `41.92 ms`，其余帧中位 `10.62 ms` / 最大 `26.73 ms`。高档 `gpu.frame_ms` 随渲染负载显著增长（`0.02–0.12 ms` → `9.77–10.81 ms`），且阴影重画帧耗时可被分辨，说明 Metal 下的 `RenderPassTimestampWrites` 延后解析路径能反映真实 GPU 工作量。

> 注：`--gpu-bench` 中的 `CPU` 列覆盖整次 `Renderer::draw(...)` 调用（含获取纹理、录制与提交），在高负载下出现的 `37.46 ms`、`42.32 ms` 偶发尾延迟与窗口实跑中单独计时的 `draw.submit`（最大 `3.032 ms`）口径不同。

### 2.4 双后端离屏对照 sanity check（`--dual-bench`）

参数：`MW_BENCH_SIZE=2560,1440 MW_BENCH_RADIUS=9 MW_BENCH_FRAMES=60 MW_BENCH_ROUNDS=1`（`--high`，预热 `20` 帧）：

| 后端 | `cpu_submit` P50/P95/P99 ms | `input_to_submit` P50/P95/P99 ms | `gpu` P50/P95/P99 ms | 时间戳来源 |
| --- | --- | --- | --- | --- |
| `wgpu` | 0.913 / 1.018 / 1.060 | 0.933 / 1.042 / 1.084 | 1.777 / 5.231 / 6.581 | `wgpu_timestamp_query` |
| `metal` | 0.911 / 1.125 / 1.150 | 0.923 / 1.142 / 1.168 | 0.718 / 0.986 / 1.949 | `metal_cmd_gpu_timestamps` |

（两组在当前 `dual-bench` 下的可见区块/三角数不完全一致：`wgpu` `316` 区块 / `183394` 三角，`metal` `1019` 区块 / `286390` 三角；本表仅用于确认 `wgpu` 的 `cpu_submit` 与 `gpu_timestamp_query` 数值正常，不作绝对性能胜负结论。）

## 3. 根因分析

### 3.1 `draw.submit` 尖峰根因

- 计时范围（[draw.rs](../../client/graphics/src/draw.rs)）：`draw.submit` 包裹 `encoder.finish()`、`queue.submit(earlier.into_iter().chain(last))` 与 `backlog.submitted(index)`。
- 同步等待核查：`wgpu-hal` `29.0.4` Metal 后端的 `queue.submit` 为异步 `commit()`，不含 `waitUntilCompleted` 或 `waitUntilScheduled`（`waitUntilScheduled` 仅出现在呈现路径）。
- 耗时构成：`encoder.finish()` 结束编码器、`wgpu-core` 集中刷新此前挂起的 `queue.write_buffer` / `queue.write_texture` 暂存写入（区块网格页、原点与间接绘制缓冲、贴图数组及界面缓冲），以及资源状态追踪/校验锁开销。
- 原报告 `16.8–27.4 ms` / `81.7 ms` 归因：debug 构建缺少优化会大幅放大 `wgpu-core` 校验/追踪锁与写入路径成本，且原报告明确注记采样时另有 nightly 客户端并发运行争用 GPU；在 release 构建（即使本机仍有后台 CPU 负载）下，`draw.submit` 已回落至平均 `0.452 ms`、最大 `3.032 ms`。

### 3.2 `gpu.frame_ms` 恒为 `0.00 ms` 根因与不可用语义

- 根因（已在 `#3951` 修复）：Apple M5 Max `Metal 4` 上同命令缓冲解析 `MTLCounterSampleBuffer` 以及 `encoder.write_timestamp` 路径均会回读 `0`；改为四槽位延后解析（[slots.rs](../../client/graphics/src/gpu_timer/slots.rs)、[readback.rs](../../client/graphics/src/gpu_timer/readback.rs)）并通过 1×1 通道的 `RenderPassTimestampWrites` 写入帧首/帧尾时间戳，再用 `parts::valid_span`（[parts.rs](../../client/graphics/src/gpu_timer/parts.rs)）过滤 `(0, 0)`、倒退或非法周期样本。
- 不支持时间戳时的语义（不会上报 `0.0`）：
  - `GpuTimer::new` 在设备不支持 `TIMESTAMP_QUERY | TIMESTAMP_QUERY_INSIDE_ENCODERS` 时返回 `None`（[gpu_timer.rs](../../client/graphics/src/gpu_timer.rs)）。
  - `Renderer::gpu_ms` 返回 `Option<f32>`（[diagnostics.rs](../../client/graphics/src/diagnostics.rs)）。
  - 探针仅在 `Some(ms)` 时写入 `gpu.frame_ms` 量表（[probe.rs](../../client/desktop/src/probe.rs)）；缺失时遥测分析报告“没有 GPU 耗时数据：设备不支持时间戳查询，无法区分 CPU 与 GPU 瓶颈。”（[analyze.rs](../../crates/mw-telemetry/src/analyze.rs)）。

## 4. 已知限制与未覆盖项

- 测量期间宿主机 `load averages` 在 `29–45`（18 核）区间，未在完全空载机器上完成绝对帧率标定，但已足以确认 `#3924` 两项缺陷在 release 构建下均不复现。
- `mw-game --bench --mode desktop --high --threads 4 --cache warm --runs 1 --radius 6 --timeout-secs 60` 本轮在 macOS 下 `new` 与 `reopen_warm` 均超时（窗口未获绘制导致 `GpuTimer` 样本为 `0`，属 `--bench` macOS 桌面模式既有问题，未纳入本单改动）。
- `Metal 4` 上 `TIMESTAMP_QUERY_INSIDE_PASSES` 未开启，因此只有整帧 `gpu.frame_ms`，无各绘制步骤 `gpu.*_ms`。
- 待 `wgpu-hal` 上游修复 Metal 4 `encoder.write_timestamp` 与同缓冲解析问题后，可再评估移除 `defer_resolve` 兼容路径。
