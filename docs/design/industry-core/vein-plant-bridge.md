# 矿脉采掘演进、共位选址与大型厂房供料桥梁

关联总单：#3233；子单：#3241；前置依赖：#3237、#3238。  
本说明固化三维矿脉从野外采掘、分级洗选到 `mw-mod-plant` 大型厂房终端的接口契约与数值预算，严禁修改 `fixtures/orders/gear-v1.json` 与既有 `v1` 当量基准。

## 一、三段式采掘演进

| 阶段 | 玩家目标与矿体形态 | 关键设备（`blocks.json`） | 输出契约 |
| --- | --- | --- | --- |
| 早期（追筋寻脉） | 手挖浅层露头、河床冲积砂矿、断层矿筋，快速完成首件 | 勘测镐、手镐、拖车 | 原矿块、`ore_chunk_*`（常规 330 微份） |
| 中期（立体采掘与分级选矿） | 沿层巷道、台阶剥离、逐层采掘平台与破碎/洗选/尾砂闭环 | `base:rig_t2` / `rig_t4` / `rig_t6`、`base:rig_controller`、`washer_t1..4`、`separator_t3..6` | `ore_chunk_*` 不倍增（`multiplies: false`），洗选 3 → 2 精粉 + 1 尾砂 |
| 后期（深部母脉与长驻工业区） | 矿根永续钻机、批量钻机与轨道碎石采集支撑原地扩容，不强迫搬家 | `base:bulk_drill_t{1,2,3}`、`base:extractor_controller`、`base:extractor_casing_t{6,7}`、`base:lift_core`、`base:lift_collector` | 批量按整数前缀守恒；轨道每次 `2d+20` 秒产 64 块 `ore_chunk_clump_{a..d}` |

## 二、区域共位选址模板（`vein_colocation.rs`）

全部逻辑显式绑定 `version = 2` 与 ADR-0014 D2 扩展盐段 `0xEF1..=0xEF3`，纯整数 64/128 位运算：

- **钢铁河谷**：每个本土 `1,024×1,024` 区域保底 1 处“层状铁矿 + 层状煤层 + 灰岩/水体”候选簇；铁矿与煤矿锚点分置相邻单元边框内侧 `±24` 格（互距固定 48 格），灰岩/水体在半径 192 格内检索，保证三要素互距 `<= 256` 格。
- **铜-硫-酸工业带**：在高湿（`zone.hydro >= 45`）或偏热（`zone.heat >= 25`）单元按确定性概率偏置斑岩铜矿与断层硫化物脉。
- **岩浆高能/稀土特区**：在高热干燥域（`zone.heat >= 55`）单元按确定性概率偏置铬/镍/铀岩浆筒。

## 三、四级品位倍率与爆破不增产护栏

| 品位壳层 | `Q10` 倍率 | 合法采掘当量（微份） | 爆破掉落上限（微份） |
| --- | ---: | ---: | ---: |
| `alteration`（蚀变围岩） | `0`（`0.00×`） | `0` | `0` |
| `low_grade`（贫矿） | `768`（`0.75×`） | `248` | `82` |
| `standard`（常规） | `1024`（`1.00×`） | `330` | `82` |
| `rich`（富矿核心） | `1792`（`1.75×`） | `578` | `82` |

炸药仅用于开路与平整地形，品位倍率不对爆破生效，爆破当量严格封顶 `330 / 4 = 82` 微份。

## 四、九种核心金属洗选与工业终端映射

`ore_recipes.rs` 保留铁、铜既有洗选与熔炼基准不变；`ore_grade_recipes.rs` 补齐 `ore_chunk_iron`/`ore_chunk_copper` 洗选衔接，以及锡/锌/铅/银/铬/铀的洗选（3 进 → 2 精粉 + 1 尾砂，3000 ms）、尾砂分离（4 尾砂 → 1 精粉，5000 ms，含铜）与精粉熔炼（3 精粉 → 2 锭 + 1 炉渣，4000 ms，`furnace_t2`）。铝土矿严格直供 T4 铝厂房 `alum_digester_t4`，不设 `furnace_t2` 捷径或死端精粉：

| 金属 | 采掘输入 | 洗选精粉 | 尾砂回收 | 精粉熔炼 / 下游终端 |
| --- | --- | --- | --- | --- |
| 铁 | `iron_ore` / `ore_chunk_iron` | `iron_dust` | `tailings → iron_dust` | `smelt_iron_dust` → `iron_ingot`；原矿直供 `works_skip_hoist` |
| 铜 | `copper_ore` / `ore_chunk_copper` | `copper_dust` | `tailings → copper_dust` | `smelt_copper_dust` → `copper_ingot`；原矿直供 `copper_flash_shaft_t4` |
| 锡 | `ore_chunk_tin` | `powder_tin` | `tailings → powder_tin` | `furnace_t2`（`3 → 2 + 1 slag`）→ `ingot_tin` |
| 锌 | `ore_chunk_zinc` | `powder_zinc` | `tailings → powder_zinc` | `furnace_t2`（`3 → 2 + 1 slag`）→ `ingot_zinc` |
| 铅 | `ore_chunk_lead` | `powder_lead` | `tailings → powder_lead` | `furnace_t2`（`3 → 2 + 1 slag`）→ `ingot_lead` |
| 银 | `ore_chunk_silver` | `powder_silver` | `tailings → powder_silver` | `furnace_t2`（`3 → 2 + 1 slag`）→ `ingot_silver` |
| 铝土 | `ore_bauxite` | （直供厂房） | （不经过洗选） | `alum_digester_t4`（铝厂房 T4，需 `lye` 与 `water`） |
| 铬 | `ore_chromium` | `powder_chromium` | `tailings → powder_chromium` | `furnace_t2`（`3 → 2 + 1 slag`）→ `ingot_chromium` |
| 铀 | `ore_uranium` | `powder_uranium` | `tailings → powder_uranium` | `furnace_t2`（`3 → 2 + 1 slag`）→ `ingot_uranium` |

## 五、`mw-mod-plant` 批量供料端口对照（单批）

实际厂房工序定义以 `crates/mw-factory-host/src/plants/{steel,copper,alum,cement}.rs` 为准（数值均为暂定）：

| 厂房 | 入口设备 / 工序 | 单批进料 | 单批耗时 | 产出 / 中间料 | 上游矿脉来源 |
| --- | --- | --- | ---: | --- | --- |
| 钢铁厂（上料） | `works_skip_hoist` | `iron_ore × 48` + `coke × 12`（焦炉 `coal × 16 → coke × 13`） | `12 s` | `furnace_burden × 12` | 钢铁河谷层状铁矿 + 煤层 |
| 钢铁厂（高炉） | `works_blast_furnace` | `furnace_burden × 12` + `hot_blast 4,800` | `12 s` | `raw_iron 5,760` + `top_gas 1,300` | 接 `works_skip_hoist` |
| 钢铁厂（出铁） | `works_casting_house` | `raw_iron 5,760` | `12 s` | `molten_iron 5,760` + `slag 14` | 接 `works_blast_furnace` |
| 铜冶炼厂 | `copper_flash_shaft_t4` → `copper_charge` | `copper_ore × 8` + `sand × 2` + `oxygen 400` | `8 s` | `copper_charge × 8` → `copper_matte × 12` + `slag × 4` | 铜-硫-酸工业带斑岩铜矿 |
| 铝厂 | `alum_digester_t4` | `ore_bauxite × 8` + `lye × 1` + `water 400` | `4 s` | `alum_liquor × 8`（下游 `alumina × 4`） | 层状/冲积铝土矿 + 灰岩（`lye`）+ 水 |
| 水泥厂 | `cement_crusher_t3` → `cement_raw_mill_t3` | `limestone × 6` + `clay × 2`（回转窑另需 `coal × 2`） | `4 s` / `8 s` | `cement_feed × 8` → `raw_meal × 8` | 钢铁河谷灰岩盖层 + 黏土 + 煤层 |

## 六、采掘吞吐预算参考

- **`bulk_drill_t1`**：`1,000 件/秒`（约 12,000 件/12 s，可覆盖单座大型高炉 `iron_ore` 进料 250 倍）；
- **`bulk_drill_t2`**：`10,000 件/秒`；
- **`bulk_drill_t3`**：`100,000 件/秒`；
- **`rig_t2` / `t4` / `t6`**：每块 `1000 / 500 / 250 ms`，覆盖半径 `4 / 8 / 16`，面向中期逐层剥离；
- **`extractor_controller`**：能级 6 每 `2000 ms`、能级 7 每 `1000 ms` 产出 1 块已完整勘测矿种。
- 本单不改动 `mw-mod-plant` 围合判定、不涉及 `#2178` 物理载具与铁路/港口/管道传输实现。
