# 决策 0014 · 三维矿脉体系架构、盐段预留与数据契约

**状态**　**待维护者确认提案**（关联总单 #3233、本单 #3234）。本文件原拟编号 `0013`；因真实载具物理决策记录（[决策 0013](0013-realistic-vehicle-physics.md)，PR #3229）已合入 `main`，按“编号顺延”规则定为 `0014`。以下 D1–D6 均采纳 #3234 建议默认值作为后续 S02–S09 规划基线；在维护者于评审中正式拍板前，提案项不自动转为硬性代码约束。

| 编号 | 议题 | 状态 | 选定基线（建议默认值） |
| --- | --- | --- | --- |
| D1 | 矿脉生成版本号 | 提案（待确认） | 沿用显式 `version = 2`，`GENERATOR_VERSION = 1` 不变 |
| D2 | `0xE__` 盐值段预留 | 提案（待确认） | 锁定 `0xE70..=0xE7F`、`0xE90..=0xE9F`、`0xEB0..=0xEBF`、`0xEF0..=0xEFF` |
| D3 | 品位表达方式 | 提案（待确认） | 不新增品位方块变体；按矿脉场实时计算 4 级壳层 + 倍率 |
| D4 | 矿体储量标定 | 提案（待确认） | 按 7 类原型分级重标定（80–12,000 块），矿根维持 WRR |
| D5 | 漂移命名与铂矿归属 | 提案（待确认） | 以 `base:clump_ore_{a,b,c,d}` 为稳定键名；`platinum` 保持镍阳极泥副产 |
| D6 | 地质取样工具命名 | 提案（待确认） | 保留 `base:tool_pick_survey`，拟新增便携 `base:tool_rock_hammer*` |

---

## 一、D1 · 矿脉生成版本号隔离

### 决策
新矿脉生成逻辑全部显式绑定 `version = 2`（通过 `hash2_versioned(2, ...)` / `hash3_versioned(2, ...)` 与 `Layer::new_versioned(2, ...)` 调用），与现有 `v2` 地下洞穴管线（`cave_zones.rs`、`cave_graph.rs`、`fault_ore_hook.rs` 等）同轨。`crates/mw-worldgen/src/hash.rs` 中的 `GENERATOR_VERSION = 1` 及全部 `v1` 默认矿床路径（`ores.rs`、`rare_ore.rs`、`scatter.rs`、`outcrop.rs`）保持零改动，确保旧存档位级一致。

### 备选方案与影响
- **备选**：独立开辟 `version = 3` 矿脉纪元。优点是与已测 `v2` 洞穴种子基准完全解耦；缺点是增加一套 `GeneratorCatalog` 注册分支与交叉维护成本。若维护者在 #2810 基准定稿后认为须隔离已发布 `v2` 种子，可在 S03 开工前把本决策修订为 `version = 3`（只需替换单处 `VEIN_VERSION` 常量）。

---

## 二、D2 · `0xE__` 盐值段预留（零冲突核验）

`crates/mw-worldgen/src/hash.rs:8` 已将 `0xE00..=0xEFF` 整体划为“地下地质带与洞穴原型”盐段。经全量核查 `crates/mw-worldgen/src/**/*.rs`，既有占用与本次预留如下：

### 2.1 既有已占用盐段（不可碰）

| 盐值范围 | 所属文件 | 用途 |
| --- | --- | --- |
| `0xE01..=0xE06` | `cave_zones.rs` | 地下地质域（热、水、构造、扭曲、深界） |
| `0xE10..=0xE19` | `cave_graph.rs` | 洞穴拓扑图节点与通道参数 |
| `0xE30..=0xE3B` | `cave_karst_geom.rs` | A1/A2 岩溶大厅与溶蚀裂隙 |
| `0xE50..=0xE53` | `cave_tectonic/dome.rs` | A3 构造穹顶 |
| `0xE58..=0xE5C` | `fault_ore_hook.rs` | A4 断层平面与旧富矿壁勾子 |
| `0xE60..=0xE63` | `cave_tectonic/vault.rs` | A5 菌根拱厅 |
| `0xE80..=0xE81` | `lava_v2.rs` | v2 局部熔岩门控与液位 |
| `0xE88..=0xE8C` | `cave_basalt.rs` | A6 玄武岩柱状厅 |
| `0xEA0..=0xEA5` | `cave_aquifer.rs` | A7 地下含水层 |
| `0xEC0..=0xEC4` | `cave_geode.rs` | A8 晶洞与岩盐带 |
| `0xED0..=0xED4` | `cave_thermal.rs` | A9 热液喷口 |
| `0xEE0..=0xEE3` | `cave_micro.rs` | 微型洞穴装饰 |

### 2.2 本系列锁定预留盐段（已核查零 `SALT_*` 冲突）

| 盐值范围 | 归属阶段 | 用途 |
| --- | --- | --- |
| `0xE70..=0xE7F` | S03 / S05 | 三维矿脉骨架：锚点、倾伏、分叉、域扭曲、洞穴耦合参数 |
| `0xE90..=0xE9F` | S04 | 品位壳层扰动、共生矿群权重、宿主岩适配判定 |
| `0xEB0..=0xEBF` | S06 | 地表征兆、露头散落、起步区矿产保底 |
| `0xEF0..=0xEFF` | 扩展预留 | 后续矿脉原型、外域扩展或 S09 回归采样专用 |

**约束**：新增常量须统一在模块顶部注明 `version = 2` 并落于对应段内；严禁复用 `0x301..=0x307`（v1 矿床）或 `0xB00+`（稀有矿团）等历史段。

---

## 三、D3 · 非方块变体品位表达模型

### 决策
**不新增** `base:ore_*_poor` / `base:ore_*_rich` 等按品位或母岩拆分的方块变体，严格遵守[世界内容清单](../design/world/content.md)「有意不做」第 12 条。矿体仍写入既有单一矿石方块，品位由纯整数矿脉场 `(version, seed, x, y, z)` 实时计算为 4 级壳层（贫晕 / 常规 / 富矿 / 富心，阈值见[三维矿脉原型](../design/world/vein-archetypes.md)）：

- **表达途径**：通过采掘掉落/精矿倍率、勘探读数与品位轮廓切片呈现空间品位梯度。
- **持久化边界**：品位是确定性空间场的纯函数，默认不写入区块体素额外元数据，避免存档膨胀。玩家已采下的原矿块在选矿链维持统一 330 微份基准。

### 备选方案
若维护者未来希望玩家能把“高品位原矿块”作为独立物品搬运或交易，则在物品层以 `ore_chunk_*` 扩展，仍不扩充方块表。

---

## 四、D4 · 矿体储量按形态分级标定

### 现状核查（`crates/mw-worldgen/src/ores.rs`）
原 `ore.md` 描述“浅层矿床初始 1,500 至 3,000 块”，但按 `ores.rs` 的 `Deposit::in_body` 公式（`ry = max(2, r * 2 / 3)`，随机系数 `(55 + u) / 100`，`u ∈ [0, 45]`）精确计算期望体量如下：

| 半径参数 | 期望体量（含矿根） | 理论上界（无抖动） |
| --- | ---: | ---: |
| `r = 6, ry = 4`（浅层铁/铜） | `≈ 415` 块 | `585` 块 |
| `r = 8, ry = 5`（中层煤/锡） | `≈ 922` 块 | `1,335` 块 |
| `r = 10, ry = 6`（深层混合） | `≈ 1,737` 块 | `2,505` 块 |

### 决策
放弃单一标尺，按形态原型重标定目标储量（完整参数见[三维矿脉原型](../design/world/vein-archetypes.md)）：

- 砂矿 `120–600` 块；稀有矿囊 `80–600` 块；网状脉群 `600–2,200` 块；
- 断层脉 `800–2,500` 块；岩浆筒 `1,200–4,500` 块；
- 层状矿床 `2,000–6,000` 块；斑岩/母脉 `3,000–12,000` 块。

**矿根**维持平滑加权轮询（WRR）永续产出语义，只允许在富心/核心区或矿床中心锚定。

---

## 五、D5 · 漂移命名与铂矿归属

### 5.1 碎石带矿团方块命名
经仓库检索：
- 运行时登记 `crates/mw-mod-worldext/src/generators.rs:25-28`（及 `tests/late_terrain.rs:33`）使用 **`clump_ore_{a,b,c,d}`**；
- 目录与设计分片（`crates/mw-content/data/catalog/world-01.json`、`crates/mw-content/data/shards/world-region-ore-tables/shard.json`、`docs/design/world/content.md:123`）使用 **`base:ore_clump_{a,b,c,d}`**；
- `assets/packs/default/blocks.json` 当前两者均未登记（仅登记了 `base:clump_rock`、`base:clump_crust`）。

**决策**：统一以运行时键名 **`base:clump_ore_{a,b,c,d}`** 为稳定主键，文档与内容分片在 S02 中对齐该键名，避免破坏已有世界模组测试与注册顺序。  
**备选**：若维护者坚持以 `base:ore_clump_{a,b,c,d}` 为主键，则在 S02 同步修改 `mw-mod-worldext` 并在 `crates/mw-sandbox/src/mapping.rs` 的 `RENAMED` 补充迁移映射。

### 5.2 铂矿（`platinum`）归属
`crates/mw-content/src/shard_items/source_recipes.rs:28` 已存在配方 `("centrifuge_t2", "ingot_nickel", 8, "ingot_platinum", 8000)`，且 `powder_platinum` / `ingot_platinum` 等后续加工物已就绪；仓库内不存在 `base:ore_platinum` 方块。

**决策**：暂保留 `platinum` 作为 `ingot_nickel` 离心/阳极泥副产链路，**暂不新增**原生 `base:ore_platinum` 方块；待深外域或岩浆筒后续扩展确认需求后另行评估。

---

## 六、D6 · 地质取样工具命名

仓库已有 `base:tool_pick_survey`（勘测镐，`crates/mw-mod-survey/src/lib.rs:46`、`crates/mw-content/data/shards/world-survey-map/shard.json:54`），开采矿体时自动记录知识等级 1。仓库内尚无地质锤相关键名。

**决策**：保持 `base:tool_pick_survey` 负责“开采自动记 1 级”；拟新增便携 **`base:tool_rock_hammer*`**（地质锤，不破坏矿体即可敲击取样、读出局部品位壳层与伴生信息，并配合岩芯柱生成品位轮廓切片，详见[勘测图层](../design/world/survey-map.md)）。  
**备选**：不新增工具，把取样/切片能力合并进 `base:tool_pick_survey` 的副交互，减少 S07 注册与图标成本。

---

## 七、协作边界、安全护栏与双端同源

### 7.1 与在途任务的硬边界

| 任务 | 归属范围 | 本系列限制 |
| --- | --- | --- |
| `#3158` | 5a–5c 洞穴评审遗留修复（`lava_v2.rs`、`cave_basalt.rs`、`cave_geode.rs`、`cave_thermal.rs`、`cave_aquifer.rs`） | S05 仅在其上叠合矿脉耦合，不顺手混改 `#3158` 修复项 |
| `#2810` | 6b 选址指标、`v1`/`v2` 性能基准、`tools/worldgen_v2_oracle.py` 与试玩坐标 | S09 复用其脚本接口并扩展矿脉度量，不重复造轮子 |
| `#1669` | 晚置阶段规则、`tools/worldgen_oracle.py`、`fixtures/worldgen/late-placement-v1.json` | 严禁修改这两个文件与晚置规则归属 |

### 7.2 爆破不增产护栏
沿用[世界内容清单](../design/world/content.md)「有意不做」第 11 条：炸药只用于开路和平整地形，方块掉落只留四分之一，机器与容器炸不坏，联机默认仅管理员可引爆。**矿脉富矿 / 富心品位倍率不得对爆破生效**，爆破掉落严禁超过常规基线四分之一上限。

### 7.3 双端同源与工程约束
- 单人进程内本地模拟与独立服务端共用 `mw-worldgen`、`mw-oredist`、`mw-survey` 纯规则；规则包严禁依赖客户端、图形设备、墙钟（`Instant::now` / `SystemTime::now`）或自建线程（`std::thread::spawn`）。
- 全流程纯整数运算，适配 `mw-coord` `wide` 64 位坐标模式（中距与叉积防溢出使用 `i128`）。
- 遵循单手写源文件 `≤ 300` 行、`≤ 24 KiB`（LF）。因 `cave_basalt.rs`（299 行）、`cave_pipeline.rs`（297 行）、`cave_thermal.rs`（290 行）、`cave_geode.rs`（289 行）、`fault_ore_hook.rs`（286 行）已逼近上限，后续矿脉耦合与新原型一律拆至独立新文件。
- 勘测接线经 `mw-packs` → `mw-mod-survey`；`mw-play` / `mw-network` 不直连 `mw-survey`，`mw-bench` 不依赖 `mw-worldgen`。

---

## 八、下游影响与待维护者确认

- **S02（#3235）**：按 D5 统一 `clump_ore_{a,b,c,d}` 与缺失矿石键名（`ore_silver`、`ore_titanium`、`ore_iridium`）的注册及 `mapping::RENAMED` 覆盖范围。
- **S03（#3236）**：按 D1（`version = 2`）、D2（`0xE70..=0xE7F`）实现纯整数胶囊距离场骨架引擎。
- **S04（#3237）**：按 D2（`0xE90..=0xE9F`）、D3、D4 实现 4 级品位壳层、共生矿群与矿根协同。
- **S05（#3238）**：协同 `#3158` 边界，挂载洞穴-矿脉耦合。
- **S06（#3239）**：按 D2（`0xEB0..=0xEBF`）落地地表征兆与起步区保底。
- **S07（#3240）**：按 D6 决定是否注册 `base:tool_rock_hammer*`，并对接 `mw-survey` 双端同源。
- **S08–S09（#3241–#3242）**：落实采掘共位选址、爆破不增产验证与 `#2810` 基准复用。

**待维护者逐条拍板**：D1（`version = 2` vs `3`）、D2（四段盐值锁定）、D3（不扩方块变体）、D4（储量重标定区间）、D5（`clump_ore_*` 主键与 `platinum` 副产定位）、D6（双工具分工 vs 合并）。
