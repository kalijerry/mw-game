# 工业核心 · 矿脉演进、选矿综合体与大型厂房供料衔接

**状态**　生效基线（关联总单 #3233、本单 #3241）。本文定义三段式采掘演进、四级品位与不增产爆破预算、九种核心金属洗选/尾砂分流闭环，以及采掘输出对接 `mw-mod-plant` 大型厂房终端的供料契约。

---

## 一、三段式采掘演进（不强制搬家）

| 阶段 | 典型工具 / 结构 | 作业对象 | 核心体验 |
| --- | --- | --- | --- |
| 早期 | 手工镐、地质锤、浅层露头、冲积砂矿 | 铁帽、砂矿、断层小矿筋 | 凭地表征兆快速定位并完成首件冶炼 |
| 中期 | `base:rig_t2` / `rig_t4` / `rig_t6`、`base:rig_controller`、洗选机与尾砂分离机 | 层状矿床、断层主脉、斑岩铜矿 | 沿层巷道与台阶剥离，原矿进入洗选/尾砂补收闭环 |
| 后期 | 矿根钻机、`bulk_drill_t{1,2,3}`、`base:extractor_controller`、`base:extractor_casing_t{6,7}`、`base:lift_core` / `base:lift_collector` | 深部母脉（含矿根）、无矿根碎石带 | 原地纵向扩容与轨道采集，不强迫玩家每 2 小时搬家 |

---

## 二、四级品位与爆破不增产预算

遵循决策 0014 D3/§7.2，常规单块原矿基准为 `330` 微份（主 `240` + 伴 `60` + 痕 `30`）：

| 品位壳层 | `Q10` 倍率 | 合法采掘当量（微份） | 爆破破坏当量（微份） | 说明 |
| --- | ---: | ---: | ---: | --- |
| 蚀变围岩 | `0` | `0` | `0` | 仅作外晕线索，不出正矿 |
| 贫晕 | `768`（`0.75×`） | `247` | `82` | 边界过渡带 |
| 常规 | `1024`（`1.00×`） | `330` | `82` | 与既有 `ore_recipes` 基准一致 |
| 富矿核心 | `1792`（`1.75×`） | `577` | `82` | 甜点区；爆破绝不享受品位放大 |

---

## 三、核心矿种洗选/分离/熔炼闭环矩阵

铁/铜沿用 `ore_recipes.rs` 既有 5 条基准配方；锡/锌/铅/银/铝土/铬/铀由 `ore_grade_recipes.rs` 补齐，均保持输入件数 `>= 主产出 + 副产出` 质量守恒：

| 矿种 | 原矿/来源 | 洗选 / 分离 | 精矿/粉 | 副产回收 | 下游工业终端 |
| --- | --- | --- | --- | --- | --- |
| 铁 | `iron_ore` / `iron_dust` | `washer_t1`（3→2+1） | `powder_iron` | `tailings` → `iron_dust` | `base:works_blast_furnace` |
| 铜 | `copper_ore` / `copper_dust` | `washer_t1`（3→2+1） | `powder_copper` | `tailings` / `slag` | `base:copper_charge` |
| 锡 | `tin_ore` | `washer_t1`（3→2+1） | `powder_tin` | `tailings` / `slag` | `furnace_t2` → `ingot_tin` |
| 锌 | `zinc_ore` | `washer_t1`（3→2+1） | `powder_zinc` | `tailings` / `slag` | `furnace_t2` → `ingot_zinc` |
| 铅 | `tailings` | `separator_t3`（4→1） | `powder_lead` | `slag` | `furnace_t2` → `ingot_lead` |
| 银 | `tailings` | `separator_t3`（4→1） | `powder_silver` | `slag` | `furnace_t2` → `ingot_silver` |
| 铝土 | `ore_bauxite` | `washer_t1`（3→2+1） | `powder_aluminum` | `tailings` / `slag` | `base:alum_digester_t4` / `ingot_aluminum` |
| 铬 | `ore_chromium` | `washer_t1`（3→2+1） | `powder_chromium` | `tailings` / `slag` | `furnace_t2` → `ingot_chromium` |
| 铀 | `ore_uranium` | `washer_t1`（3→2+1） | `powder_uranium` | `tailings` / `slag` | `furnace_t2` → `ingot_uranium` |

水泥与溶剂石料（灰岩/黏土/砂岩）由共位钢铁河谷直供 `base:cement_raw_mill_t3`。

---

## 四、区域共位工业模板（`vein_colocation.rs`）

- **钢铁河谷**：每 `1,024×1,024` 瓦片强制保障 ≥ 1 处“层状铁矿 + 煤层 + 水体/灰岩”互距 `≤ 256` 格候选簇，直通 `works_blast_furnace` 与 `cement_raw_mill_t3`。
- **铜-硫-酸工业带**：每瓦片错位布置 1 对“斑岩铜矿 + 硫化物脉”，服务 `copper_charge` 与酸浸/化工线。
- 其余矿脉格保持随机分布，每 `1,024×1,024` 瓦片至少维持 `4` 类不同三维原型。
