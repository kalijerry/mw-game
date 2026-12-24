# Metal 视觉对等 D4：决策 0003 双后端对照基准与单侧回退终验（#4315）

- 依据文档：[决策 0003：原生桌面客户端的五条架构原则](../decisions/0003-native-client.md)（「何时替换，怎样回退」）
- 基线提交：`d90ec568e`（含 Wave 1 全部三单：D1 #4316 `6406aacb3c`、D3 #4317 `78a7b7da6a`、D2 #4318 `d90ec568e`）
- 关联任务：`#4315`（父单 `#4303`，`Refs #3919 #3638`）
- 默认后端策略：保留 `--backend=wgpu` 为唯一默认后端，重启即可单侧回退；现有 `wgpu` 离线基准参数（`--gpu-bench`、`--gpu-compare`、`--bench`、`--frame-bench`、`--audit`）行为不变，在 `--backend=metal` 下仍按原有规则拒绝。

## 1. 测试环境与口径

| 项目 | 实测值 |
| --- | --- |
| 设备 | `Apple M5 Max`（统一内存 `48 GiB` / `51539607552` 字节） |
| 操作系统 | `macOS 27.3.1`（Build `26C91`） |
| 图形接口 | `wgpu`（Metal 后端，`MSAA 4`） vs 原生 `mw-metal`（`Metal4` / `Apple10` / `unified=true`） |
| 构建档位 | `release`（`--locked --release -p mw-desktop --bin mw-game`） |
| 场景参数 | 种子 `2026`，昼夜时刻 `12/24 = 0.5`（冻结），水平视距 `radius_h = 8`（`radius_v = 3`，`lod = rings_for(8, 4)`），已加载 `1576` 区块，上传 `841` 份非空网格（坐标排序一致） |
| 分辨率与轨迹 | `1280×720`，`MW_BENCH_MOTION=turn`（每帧偏航 `+0.75°`），预热 `20` 帧，正式测量 `3 轮 × 60 帧 = 180 帧/次` |
| 系统负载 | `22:30` 起测 `load averages: 20.31 20.33 18.06`；`22:30:22` 结束 `load averages: 18.59 19.91 17.94` |

> 说明：基准期间宿主机处于高负载（`load avg ~18.6–20.3`），冷启动绝对耗时存在波动；因此采用 `wgpu -> metal -> wgpu -> metal` 交替执行消除单边漂移，并单独列出冷启动与稳态数据。

### 统计口径

- `cpu_submit`：`draw()` 提交至返回之间的 CPU 耗时（`metal` 在 `measure_gpu` 开启时用总墙钟耗时减去硬件 GPU 时间戳估算）。
- `input_to_submit`：从 `FrameInput`/相机轨迹更新开始至 `draw()` 提交返回的延迟。
- `gpu`：`wgpu` 使用 `wgpu_timestamp_query`；`metal` 使用 `MTLCommandBuffer::GPUStartTime..GPUEndTime` 硬件时间戳（`client/metal/Cargo.toml` 仅启用已存在于 `client/Cargo.lock` 的 `objc2-core-foundation` 特性）。
- 内存：同时记录进程内 `ps -o rss=`、`/usr/bin/time -l` 的 `maximum resident set size` 与 `peak memory footprint`，以及 `metal` 专属的 `MTLDevice::currentAllocatedSize` 峰值（`wgpu` 无对应直接查询接口，记为 `n/a`）。

## 2. 复现命令

```bash
# 1) 构建 release 可执行文件
cargo build --manifest-path client/Cargo.toml --locked --release -p mw-desktop --bin mw-game

# 2) 双后端交替对照（临时目录放 /tmp，测完删除，不提交截图）
OUT=/tmp/mw-dual-bench-4315
mkdir -p "$OUT/b1_wgpu" "$OUT/b2_metal" "$OUT/b3_wgpu" "$OUT/b4_metal" "$OUT/h1_wgpu" "$OUT/h2_metal"
export MW_BENCH_SIZE=1280,720 MW_BENCH_RADIUS=8 MW_BENCH_WARMUP=20 MW_BENCH_FRAMES=60 MW_BENCH_ROUNDS=3 MW_BENCH_MOTION=turn
/usr/bin/time -l ./client/target/release/mw-game --backend=wgpu --dual-bench "$OUT/b1_wgpu"
/usr/bin/time -l ./client/target/release/mw-game --backend=metal --dual-bench "$OUT/b2_metal"
/usr/bin/time -l ./client/target/release/mw-game --backend=wgpu --dual-bench "$OUT/b3_wgpu"
/usr/bin/time -l ./client/target/release/mw-game --backend=metal --dual-bench "$OUT/b4_metal"
/usr/bin/time -l ./client/target/release/mw-game --backend=wgpu --high --dual-bench "$OUT/h1_wgpu"
/usr/bin/time -l ./client/target/release/mw-game --backend=metal --high --dual-bench "$OUT/h2_metal"
```

## 3. 冷启动与管线加载耗时（单列，单位：ms）

| 组别 | 后端 | 档位 | 世界准备 (`world_init`) | 渲染器初始化 (`renderer_init`) | 贴图/管线 (`tiles_upload`) | 初始网格上传 (`chunks_upload`) | 首帧 (`first_frame`) |
| --- | --- | --- | ---: | ---: | ---: | ---: | ---: |
| `b1_wgpu` | `wgpu` | `Baseline` | 1160.69 | 31.92 | 237.26 | 8.28 | 13.86 |
| `b2_metal`（首次） | `metal` | `Baseline` | 2131.06 | 906.68 | 108.59 | 8.28 | 14.02 |
| `b3_wgpu` | `wgpu` | `Baseline` | 1014.95 | 21.78 | 236.88 | 7.73 | 12.33 |
| `b4_metal`（缓存已热） | `metal` | `Baseline` | 1016.68 | 76.03 | 71.74 | 8.44 | 13.18 |
| `h1_wgpu` | `wgpu` | `High` | 1014.43 | 16.27 | 4116.48 | 118.51 | 16.35 |
| `h2_metal` | `metal` | `High` | 1098.60 | 82.08 | 71.91 | 8.22 | 12.85 |

说明：
- `b2_metal` 为首次进程编译 Metal 着色管线，`renderer_init = 906.68 ms`；系统着色器缓存预热后（`b4_metal` / `h2_metal`）降至 `76.03–82.08 ms`。
- `h1_wgpu` 在 `--high` 下触发分层光影管线首次编译，`tiles_upload` 升至 `4116.48 ms`；当前 `mw-metal` 记录 `tier` 状态但尚未按档位切换多套着色管线，因此 `h2_metal` 耗时与 `Baseline` 接近。

## 4. 稳态帧耗时与延迟对照（单位：ms，每组 `n = 180`）

| 组别 | 后端 / 档位 | 绘制区块数 | `cpu_submit` P50 / P95 / P99 | `input_to_submit` P50 / P95 / P99 | `gpu` P50 / P95 / P99 |
| --- | --- | ---: | --- | --- | --- |
| `b1_wgpu` | `wgpu` / `Baseline` | 253 | 0.200 / 0.386 / 0.485 | 0.213 / 0.416 / 0.622 | 0.088 / 0.315 / 0.630 |
| `b2_metal` | `metal` / `Baseline` | 841 | 0.573 / 0.597 / 0.937 | 0.575 / 0.601 / 0.944 | 0.349 / 0.435 / 0.485 |
| `b3_wgpu` | `wgpu` / `Baseline` | 253 | 0.189 / 0.256 / 0.338 | 0.196 / 0.264 / 0.363 | 0.139 / 0.509 / 0.639 |
| `b4_metal` | `metal` / `Baseline` | 841 | 0.575 / 0.611 / 1.031 | 0.578 / 0.613 / 1.036 | 0.353 / 0.458 / 0.487 |
| `h1_wgpu` | `wgpu` / `High` | 253 | 0.323 / 3.558 / 28.258 | 0.345 / 3.600 / 28.280 | 0.083 / 0.416 / 0.853 |
| `h2_metal` | `metal` / `High` | 841 | 0.575 / 0.629 / 0.901 | 0.577 / 0.632 / 0.913 | 0.352 / 0.458 / 0.495 |

关键观察：
1. **CPU 提交与 GPU 中位数**：`wgpu` 在 `Baseline` 下 CPU 提交 P50 约 `0.189–0.200 ms`，GPU P50 约 `0.088–0.139 ms`；`metal` CPU 提交 P50 约 `0.573–0.575 ms`，GPU P50 约 `0.349–0.353 ms`。主因是 `mw-metal` 当前**尚未接入视锥剔除与 GPU 间接批绘制**，每帧绘制全部 `841` 个已上传区块（`257,036` 三角形），是 `wgpu`（`253` 个视锥内区块）的 `3.32×`。
2. **GPU 尾延迟（P99）**：`metal` 在 `Baseline` 下的 GPU P99（`0.485–0.487 ms`）低于 `wgpu`（`0.630–0.639 ms`），即便绘制区块数多出 `3.32×`，帧时间分布仍更收敛。
3. **`--high` 档位差异**：`h1_wgpu` 在本轮高负载下出现 CPU 提交尾峰（P99 `28.258 ms`），而 GPU P50 仍为 `0.083 ms`；`h2_metal` 因当前未实现按 `Tier` 区分的完整分层管线，仅反映基线着色开销。

## 5. 内存与显存占用

| 组别 | 后端 / 档位 | `ps` RSS (KiB) | OS `max RSS` (KiB) | OS `peak footprint` (MiB) | `MTLDevice::currentAllocatedSize` 峰值 |
| --- | --- | ---: | ---: | ---: | ---: |
| `b1_wgpu` | `wgpu` / `Baseline` | 332,960 | 341,168 | 630.8 | `n/a` |
| `b2_metal` | `metal` / `Baseline` | 379,056 | 386,480 | 667.5 | `119,291,904` 字节（`113.8 MiB`） |
| `b3_wgpu` | `wgpu` / `Baseline` | 333,584 | 341,888 | 622.2 | `n/a` |
| `b4_metal` | `metal` / `Baseline` | 374,176 | 381,584 | 666.6 | `119,291,904` 字节（`113.8 MiB`） |
| `h1_wgpu` | `wgpu` / `High` | 380,176 | 388,496 | 666.5 | `n/a` |
| `h2_metal` | `metal` / `High` | 371,856 | 379,536 | 670.8 | `119,291,904` 字节（`113.8 MiB`） |

## 6. 同场景画面误差对照（参考帧 `index = 30`，`1280×720`）

| 对照组合 | 平均 RGB（A vs B） | MAE (/255) | RMSE (/255) | 最大通道差 >8 / >16 / >32 | 上半屏 / 下半屏 MAE |
| --- | --- | ---: | ---: | --- | --- |
| `b1_wgpu` vs `b2_metal` | `[91.9, 119.9, 83.8]` vs `[100.4, 131.0, 88.3]` | 14.68 (5.76%) | 23.01 | 48.97% / 36.17% / 30.65% | 5.38 / 23.99 |
| `b3_wgpu` vs `b4_metal` | `[91.9, 119.9, 83.8]` vs `[100.4, 131.0, 88.3]` | 14.68 (5.76%) | 23.01 | 48.97% / 36.17% / 30.65% | 5.38 / 23.99 |
| `h1_wgpu` vs `h2_metal` | `[91.9, 119.9, 83.8]` vs `[100.4, 131.0, 88.3]` | 14.69 (5.76%) | 23.01 | 48.99% / 36.20% / 30.66% | 5.39 / 23.99 |
| `b1_wgpu` vs `b3_wgpu`（自洽） | 完全一致 | 0.00 (0.00%) | 0.00 | 0.00% / 0.00% / 0.00% | 0.00 / 0.00 |
| `b2_metal` vs `b4_metal`（自洽） | 完全一致 | 0.00 (0.00%) | 0.11 | 0.00% / 0.00% / 0.00% | 0.00 / 0.00 |

视觉核对结论：
- 几何构图、树木轮廓、草花分布、远景雾化边界与天空渐变在两套后端下完全对齐；
- 误差主要集中在下半屏地面受光区域（`bottom_half_MAE = 23.99`，`top_half_MAE = 5.38`），表现为 `metal` 整体色调略亮且略偏暖（平均 RGB 高 `+8.5 / +11.1 / +4.5`），属于环境光/日光着色曲线差异，未见破面、缺失贴图或坐标错位；
- 两套后端各自两次独立运行的自洽误差均为 `MAE = 0.00`。
- 临时截图仅保存在 `/tmp/mw-dual-bench-4315/` 并在验收后立即删除，未提交任何 PNG 到仓库。

## 7. 单侧切换与重启回退验证（`wgpu -> metal -> wgpu`）

依次执行三次独立进程重启：

1. 默认 `wgpu`（不传 `--backend`）：`./client/target/release/mw-game --dual-bench .../s1_wgpu`
2. 切换 `metal`：`./client/target/release/mw-game --backend=metal --dual-bench .../s2_metal`
3. 回退 `wgpu`（不传 `--backend`）：`./client/target/release/mw-game --dual-bench .../s3_wgpu`

三次进程输出的世界状态、选中格与移动探针结果逐字段完全一致：

```json
{
  "controls": {
    "before": [0.5, 77.0, -127.5],
    "end": [0, 77, -129],
    "moved": 0.05437500774860382,
    "ok": true,
    "source": "seeded_world",
    "start": [0, 76, -132]
  },
  "eye": [0.5, 80.62000000476837, -127.5],
  "loaded_chunks": 1576,
  "mesh_count": 841,
  "player_look": [0.0, 0.0],
  "player_pos": [0.5, 79.0, -127.5],
  "seed": 2026,
  "target": {
    "cell": [0, 80, -133],
    "distance": 4.5,
    "normal": [0, 0, 1]
  }
}
```

此外已核对：
- `./client/target/release/mw-game --smoke`（默认 `wgpu`）正常通过；
- `./client/target/release/mw-game --backend=metal --smoke` 正常通过（`Metal4 / Apple10`，`MetalFxTemporal` 超分启用，`429x241 -> 640x360`）；
- `./client/target/release/mw-game --backend=metal --gpu-bench /tmp/unused` 仍正确拒绝，未破坏原有 `wgpu` 离线基准约定。

## 8. 结论与后续事项

依据决策 0003 的对照与回退准则：
- **单侧切换与回退均已验证通过**，共享世界状态、选中格、移动控制结果与几何构图完全一致，默认 `wgpu` 路径未受影响。
- **建议现阶段继续保持 `wgpu` 为默认渲染器**，`--backend=metal` 作为并行可选后端继续演进；在考虑切换默认前，建议优先补齐：
  1. `mw-metal` 世界体素视锥剔除与间接批绘制（当前全量绘制 `841` 块 vs `wgpu` `253` 块，是 `cpu_submit` 与 GPU P50 差距主因）；
  2. `world_voxel.wgsl` 与 `wgpu` 默认着色管线的亮度/色温曲线校准（收敛下半屏 `MAE = 23.99`）；
  3. 按光影档位（`Tier`）区分的完整分层管线与调试窥视 `peek` 能力。
- **限制说明**：本次对照在离屏 `1280×720`、`Baseline`/`High`、静态/匀速转身场景与高负载主机下测得；窗口交换链 `present` 延迟、真实雨雪/水体/动态实体并发压力以及 `MetalFX` 超分与插帧端到端画质对照仍待后续低负载窗口实测补充。
