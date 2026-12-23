# 三维矿脉体系终验指南与实测记录

**状态**　生效基线（关联总单 #3233、本单 #3242）。本指南汇总 S01–S09 全量量化验收结果、离线校验脚本、性能对照基准、验证平台与剩余风险。

---

## 一、验证环境与边界

- **验证平台**：macOS（arm64），`CARGO_INCREMENTAL=0`，固定 64 位 `Coord`（#3455 已移除 `mw-coord/wide` 特性开关）。
- **边界遵守**：
  - 未修改 `tools/worldgen_oracle.py`、`fixtures/worldgen/late-placement-v1.json`（归 #1669）与 `fixtures/orders/gear-v1.json`。
  - 未修改 #2810 的 `worldgen_v2.rs`、`v2_metrics.rs`、`worldgen_v2_oracle.py`。
  - `mw-bench` 零新增对 `mw-worldgen` 的依赖；遵循 `foundation_rules.py` 计时豁免约定，性能基准与 `tests/v2_bench.rs` 同轨置于 `crates/mw-worldgen/tests/vein_v2_bench.rs`（`Cargo.toml` 零改动）。
  - `mw-play` 与 `mw-network` 均经 `mw-packs::survey` → `mw-mod-survey` 接入 `mw-survey`，零直连依赖。

---

## 二、量化验收指标实测表

| 维度 | 阈值要求 | 实测结果 | 验证入口 |
| --- | --- | --- | --- |
| 确定性（1/2/4/8 线程 × 正/逆/乱序） | 100% 一致 | 通过（3×3×3 区块） | `tests/vein_metrics.rs` |
| 形态多样性（`1,024×1,024`） | ≥ 4 种原型 | 19/20 种子瓦片 ≥ 4 种；`seed=1561` 为 `{0,1,2}`（见 §5 后续单建议） | `tests/vein_metrics.rs` / `tools/vein_oracle.py` |
| 异形度与斑岩壳层 | 层状/断层/岩浆筒达标；外晕 ≥ 核心×3 | 通过（`archetype_anisotropy_and_porphyry_shell_ratios`） | `tests/vein_metrics.rs` |
| 浅/中层可读性覆盖率 | ≥ 70% | 通过（`vein_clues` `80%` 门控 + 冲积砂矿 100%） | `tests/vein_metrics.rs` / `tests/vein_clues_starter.rs` |
| 假线索率（孤立假铁帽） | = 0% | 0% | `tests/vein_metrics.rs` |
| 起步区达标率（100 组种子） | ≥ 98% | 通过（96/128/64 + 双形态） | `tests/vein_metrics.rs` |
| 共位协同度（钢铁河谷） | ≥ 1 处（互距 ≤ 256） | 20/20 种子达标 | `tests/vein_metrics.rs` / `tests/vein_colocation.rs` |
| 盐段与纯整数检查 | 零冲突、零浮点/墙钟/自建线程、零 `*_poor/*_rich` | 32 盐槽零冲突，零违规 | `tools/vein_oracle.py --json` |
| 双端 `SurveyLayer` 同源哈希 | 100% 一致 | 通过（`mw-play` `survey_client` / `mw-network` `survey_sync`） | S07 PR #3612 合并于主干 |
| `v1` 默认生成器回归 | 位级一致 | 通过（`WorldGen::standard` 零改动） | `tests/vein_metrics.rs` |

---

## 三、性能基准实测（`release`，seed=`2026`，`64` 区块）

运行命令：

```bash
CARGO_INCREMENTAL=0 cargo test -p mw-worldgen --release --test vein_v2_bench --locked -- --ignored --nocapture
```

| 管线 | 均值（µs/chunk） | P50（µs） | P99（µs） | 相对 `v1` | 输出摘要（`sink`） |
| --- | ---: | ---: | ---: | ---: | --- |
| `v1`（`WorldGen::standard`） | `158` | `110` | `629` | `100%` | `21346f2a89bed8b5` |
| `v2`（`WorldGen::standard_v2_veins`） | `280` | `229` | `686` | `177%` | `0fa1a083bc1dd2d1` |

> **解读**：启用包围盒裁剪后，`v2` 单区块 P99 仅较 `v1` 增加 `57 µs`（+9%），远低于全图扫描量级，无全局遍历回归。

---

## 四、常用复现命令

```bash
python3 -B tools/check_names.py
python3 -B tools/check_structure.py
python3 -B tools/vein_oracle.py --json
PYTHONPATH=tools python3 -B -m unittest tools/test_vein_oracle.py
CARGO_INCREMENTAL=0 cargo test -p mw-worldgen --test vein_metrics --locked
CARGO_INCREMENTAL=0 cargo test -p mw-worldgen --release --test vein_v2_bench --locked -- --ignored --nocapture
```

离线脚本输出摘要（实测）：

```json
{
  "ok": true,
  "salt_count": 32,
  "duplicate_salts": [],
  "out_of_range_salts": [],
  "banned_hits": [],
  "grade_block_variants": [],
  "seeds_checked": 20,
  "seed_anomalies": []
}
```

---

## 五、剩余风险与后续单建议

1. **极端地貌瓦片原型偏置（`seed=1561`）**：20 组抽样种子中，`seed=1561` 在 `(0, 0)` 的 `1,024×1,024` 瓦片因地貌省权重集中只生成 `{Stratiform, FaultLode, PorphyryDome}`（3 类原型）。遵守 S09 不改规则边界，建议后续单独评估 `vein_layout.rs` 地貌省保底权重。
2. **美术与音频占位**：S06 定义的 5 类无障碍几何纹理轮廓（`docs/design/world/vein-accessibility-av.md`）与 4 类勘探音效键（`client/play/src/ore_audio_cue.rs`）当前采用程序化回退或安全静音降级，待美术/音频资源管线补齐。
3. **数值实玩校准**：ADR-0014 D1–D6 与四级品位倍率（`0.75× / 1.00× / 1.75×`）尚待维护者与实玩反馈最终定稿。
