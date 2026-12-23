# 世界 · 三维矿脉原型、胶囊距离场与矿种共生规范

**状态**　**待维护者确认提案**（关联总单 #3233、本单 #3234；架构决策见[决策 0014](../../decisions/0014-vein-system.md)）。文中键名严格遵循仓库现状：无标记表示已在 `assets/packs/default/blocks.json` 登记；`†` 表示已在分片、`mw-mod-worldext`、`mw-worldgen`（含 `cave_blocks_v2.rs` 可选追加规格）中出现、待 S02 与基础包统一对齐；`*` 表示本系列拟新增键名。

---

## 一、7 类三维矿脉形态原型参数表

以下目标体量与形态红线对齐总单 #3233 量化要求及决策 0014 D4，具体数值在 S09 实测中按种子抽样校准：

| 原型代号 | 中文名 | 目标体量（块） | 关键几何参数（格） | 异形度与结构红线 | 矿根策略 |
| --- | --- | ---: | --- | --- | --- |
| `stratiform` | 层状矿床 | `2,000–6,000` | 水平跨度 `24–56`，厚度 `2–5`，小幅褶皱 `±2` | 水平跨度 / 厚度 `≥ 6` | 居中厚带至多 1 个 |
| `fault_lode` | 断层裂隙脉 | `800–2,500` | 主脉长 `28–64`，半宽 `1–3`，倾角 `60°–80°` | 主轴 / 最窄轴 `≥ 5`，分叉 `≥ 1` | 主交汇节点至多 1 个 |
| `porphyry` | 斑岩/母脉 | `3,000–12,000` | 外晕半径 `14–28`，纵横比 `0.7–1.2` | `≥ 3` 同心品位档，外晕体积 `≥ 核心 × 3` | 核心区中心 1 个 |
| `magmatic_pipe` | 岩浆筒/烟囱 | `1,200–4,500` | 水平半径 `4–9`，垂高 `24–52`，倾伏 `75°–90°` | 垂向 / 水平 `≥ 2.5` | 深部颈口至多 1 个 |
| `placer` | 砂矿/冲积层 | `120–600` | 沿古河道/水岸长 `16–40`，宽 `3–8`，厚 `1–3` | 近地表扁平，依附河床/海岸 | 无矿根（可再生靠外域） |
| `pod` | 稀有矿囊 | `80–600` | `2–5` 个豆荚簇串珠，单囊半径 `2–5` | 簇间有细脉或宿主岩晕连接 | 无矿根或仅深层主囊 1 个 |
| `vein_swarm` | 网状脉群 | `600–2,200` | 主干长 `20–44`，`2–4` 条次级分叉细脉，半宽 `1–2` | 分叉 `≥ 2`，呈树枝/交叉网 | 主干节点至多 1 个 |

> **多样性红线**：每 `1,024 × 1,024` 标准区域内至少出现 `4` 种原型；退化近似单一均匀椭球的矿床占比 `≤ 25%`。

---

## 二、纯整数胶囊距离场算法规约

为确保跨平台、跨线程与 `mw-coord` `wide` 64 位坐标下 100% 位级一致，骨架引擎**严禁使用 `f32`/`f64`**，全部几何运算采用 `i64` 与中间 `i128`。

### 2.1 骨架图元
每条矿脉由 `1..=K` 段变半径胶囊线段 `S = (A, B, r_a, r_b, sx, sy, sz)` 组成（`A, B ∈ i64³` 为端点 world 坐标，`r_a, r_b ∈ [1, 32]` 为两端半径，`(sx, sy, sz)` 为定点 `1000` 各向异性缩放，用于压扁层状或拉长筒状）。所有线段均由 `(version = 2, seed, salt ∈ 0xE70..=0xE7F, cell_x, cell_z)` 纯确定性派生。

### 2.2 点到变半径胶囊的定点距离场
对采样格 `P = (px, py, pz)` 与线段 `(A, B)`（先执行 `i64` 差值并转 `i128` 防 `wide` 坐标溢出）：

1. **各向异性偏移**：
   `ux = (px - Ax) * sx`, `uy = (py - Ay) * sy`, `uz = (pz - Az) * sz`；
   `vx = (Bx - Ax) * sx`, `vy = (By - Ay) * sy`, `vz = (Bz - Az) * sz`。
2. **投影参数（定点 `0..=1024`）**：
   `len2 = max(1, vx² + vy² + vz²)`（`i128`）；
   `dot = ux·vx + uy·vy + uz·vz`；
   `t_num = clamp(dot, 0, len2)`；
   `t_q = (t_num * 1024) / len2`（整数 ∈ `[0, 1024]`）。
3. **垂距与插值半径（同量纲放大 `1024` 倍）**：
   `cx = (vx * t_q) / 1024`, `cy = (vy * t_q) / 1024`, `cz = (vz * t_q) / 1024`；
   `dx = ux - cx`, `dy = uy - cy`, `dz = uz - cz`；
   `d_scaled = isqrt(dx² + dy² + dz²)`（整数平方根，单位：`1/1000` 格）；
   `r_eff = (r_a * (1024 - t_q) + r_b * t_q) * 1000 / 1024`。
4. **域扭曲**：使用 `Layer::new_versioned(2, salt_warp, 12, amp)`（`salt_warp ∈ 0xE70..=0xE7F`，`amp ∈ [0, 2500]` 即 `0–2.5` 格）对 `d_scaled` 叠加有界扰动：
   `d_eff = max(0, d_scaled + warp)`。
5. **并集归并**：多段胶囊取最小归一化比值 `q = min_i (d_eff_i * 1000 / max(1, r_eff_i))`。当 `q ≤ 1000` 时判定格 `P` 落入矿脉体内。

### 2.3 包围盒裁剪与跨区块一致
- 每个骨架节点在构造时预计算整数 `AABB`（端点包围盒外扩 `max(r_a, r_b) + ceil(amp/1000) + 1`）。
- 单个 `16×16×16` 区块生成时仅枚举邻域矿脉格（半径按最大跨度截断，例如 `±1` 格）内 `AABB` 与本区块相交的骨架。
- 生成结果与 `Chunk` 访问顺序、工作线程数无关。

### 2.4 `0xE__` 盐值分配（绑定 `version = 2`）

| 盐段 | 分配子域 | 典型常量示例 |
| --- | --- | --- |
| `0xE70..=0xE7F` | 矿脉骨架 | 选址门控、原型抽取、倾伏方向、主段长度、分叉计数、域扭曲、各向异性 |
| `0xE90..=0xE9F` | 品位与共生 | 品位壳层边界抖动、主/伴/痕量选矿、宿主适配偏置、矿根定位 |
| `0xEB0..=0xEBF` | 地表征兆与保底 | 露头簇散布、蚀变晕、浮土指示物、起步区保底矿脉 |

---

## 三、四级品位壳层阈值与倍率规约

遵循[决策 0014](../../decisions/0014-vein-system.md) D3，不新增品位方块变体；按归一化距离比值 `q ∈ [0, 1000]`（可叠加 `0xE90..=0xE9F` 的 `±60` 有界整数扰动）实时计算 4 级壳层：

| 品位等级 | 枚举建议 | 阈值 `q`（暂定） | 采掘倍率（暂定） | 当量基准与说明 |
| --- | --- | ---: | ---: | --- |
| 富心 | `Grade::Core` | `[0, 250]` | `2.00×` | 主矿高纯聚心；矿床中心/节点可挂接 `base:ore_root_*` |
| 富矿 | `Grade::Rich` | `(250, 520]` | `1.50×` | 工业采掘主要甜点区，副产稳定伴生矿 |
| 常规 | `Grade::Standard` | `(520, 820]` | `1.00×` | 对齐现行 330 微份基准（主 240 / 伴 60 / 痕 30） |
| 贫晕 | `Grade::Poor` | `(820, 1000]` | `0.75×` | 外圈过渡晕，伴生与痕量矿占比上调，提示矿体边界 |

> **护栏**：
> 1. 爆破破坏一律**不享受** `> 1.00×` 倍率，且遵循总掉落四分之一上限（见决策 0014 §7.2）。
> 2. 斑岩原型须满足外晕体积（`Standard + Poor`）`≥ Core × 3`。
> 3. 品位倍率在 S04 落地时须给出独立手算的守恒样例，避免绕开 330 微份微账本。

---

## 四、13 组矿种 × 原型 × 宿主岩 × 副产共生映射表

图例：无标 = `blocks.json` 已登记；`†` = 仅在分片/`mw-mod-worldext`/`cave_blocks_v2.rs` 等代码中声明、待 S02 收口；`*` = 拟新增。

| # | 主矿键名 | 首选 / 次选原型 | 深度带（Y） | 常见宿主岩 | 伴生 / 痕量矿 | 地质说明 |
| ---: | --- | --- | --- | --- | --- | --- |
| 1 | `base:ore_iron` | `stratiform` / `fault_lode` | `12–78` | `base:stone`, `base:deep_stone`, `base:red_shale†` | `base:ore_coal`, `base:ore_copper` / `base:ore_zinc` | 沉积条带主干，常与煤及灰岩共位 |
| 2 | `base:ore_copper` | `porphyry` / `vein_swarm` | `16–76` | `base:stone`, `base:basalt`, `base:sandstone` | `base:ore_iron`, `base:ore_gold` / `base:ore_nickel` | 宽晕斑岩体，外晕富集伴生 |
| 3 | `base:ore_coal` | `stratiform` | `20–68` | `base:sandstone`, `base:stone`, `base:mud` | `base:ore_tin` / `base:ore_sulfur` | 平缓厚薄交替煤层，与铁共位成区 |
| 4 | `base:ore_tin` | `vein_swarm` / `placer` | `16–52` | `base:stone`, `base:deep_stone`, `base:gravel` | `base:ore_coal`, `base:ore_tungsten` / `base:ore_quartz` | 高温细脉及下游河床砂锡 |
| 5 | `base:ore_zinc` | `fault_lode` | `10–48` | `base:limestone`, `base:stone`, `base:travertine†` | `base:ore_lead`, `base:ore_silver†` / `base:ore_sulfur` | 碳酸盐断层裂隙充填，常伴生铅 |
| 6 | `base:ore_nickel` | `magmatic_pipe` | `5–44` | `base:basalt`, `base:cooled_basalt`, `base:deep_stone` | `base:ore_iron`, `base:ore_copper` / `base:ore_sulfur` | 垂向熔岩筒；`platinum` 保持镍阳极泥副产 |
| 7 | `base:ore_sulfur` | `magmatic_pipe` / `pod` | `8–56` | `base:basalt`, `base:vent_sinter†`, `base:slag_rock` | `base:ore_coal`, `base:ore_iron` / `base:ore_quartz` | 热液喷口与火山边缘富集 |
| 8 | `base:ore_quartz` | `vein_swarm` / `pod` | `8–60` | `base:sandstone`, `base:deep_stone`, `base:geode_rind†` | `base:ore_gold`, `base:ore_silver†` / `base:ore_tin` | 晶洞外壳内侧及硅质细脉 |
| 9 | `base:ore_gold` | `placer` / `vein_swarm` | `6–64` | `base:gravel`, `base:sand`, `base:stone` | `base:ore_quartz`, `base:ore_silver†` / `base:ore_lead` | 浅表冲积砂金与深部石英金脉 |
| 10 | `base:ore_lead` | `fault_lode` | `8–44` | `base:limestone`, `base:marble`, `base:deep_stone` | `base:ore_zinc`, `base:ore_silver†` / `base:ore_sulfur` | 铅锌银共生断层脉 |
| 11 | `base:ore_bauxite` | `stratiform` / `placer` | `44–84` | `base:red_sand`, `base:clay`, `base:ore_clay` | `base:ore_iron` / `base:ore_quartz` | 浅表红土风化层状矿床 |
| 12 | `base:ore_chromium` | `magmatic_pipe` / `stratiform` | `5–32` | `base:deep_stone`, `base:basalt`, `base:cooled_basalt` | `base:ore_iron` / `base:ore_nickel` | 深层超基性岩浆筒与层状带 |
| 13 | `base:ore_uranium` | `pod` / `fault_lode` | `5–28` | `base:deep_stone`, `base:sandstone`, `base:moss_stone` | `base:ore_tin`, `base:ore_lead` / `base:ore_quartz` | 深层稀疏矿囊，严格依赖高阶勘探 |

### 4.1 外域与特殊键名衔接备注（不计入本土 13 组）
- **外域金属矿**：`base:ore_tungsten`（远外域特产，已登记 `blocks.json`，配 `fault_lode` / `vein_swarm`）、`base:ore_silver†`（`near`/`home`，配 `fault_lode`）、`base:ore_titanium†`（近外域特产，配 `magmatic_pipe` / `stratiform`）、`base:ore_iridium†`（深外域特产，配 `pod` / `magmatic_pipe`）。
- **碎石带矿团**：`base:clump_ore_{a,b,c,d}†`（以运行时键名为准，见决策 0014 D5，无矿根）。
- **铂（`platinum`）**：无 `base:ore_platinum` 方块，保持由物品 `base:ingot_nickel` 经 `centrifuge_t2` 产出的既有途径。
- **矿根**：`base:ore_root_{0,1,2,3,4,7,8}` 已在 `blocks.json` 登记；`base:ore_root_{5,6,9,10,11}†` 在分片/`mw-mod-worldext` 中声明，待 S02 对齐。

---

## 五、洞穴原型耦合与地表征兆规则

| 洞穴/地表结构 | 关联矿脉原型 | 耦合规则（S05 / S06） |
| --- | --- | --- |
| A4 断层裂谷（`fault_ore_hook.rs`） | `fault_lode` | 沿断层壁生成连续矿筋而非随机噪点，与宿主/深度匹配 |
| A6 玄武岩柱厅与局部熔岩 | `magmatic_pipe` | 柱厅深部侧壁附着镍/铬/硫筒体，严禁覆盖受保护方块 |
| A7 地下含水层与砾滩 | `placer` | 岸线砾滩与古河道附近生成砂金/砂锡/铝土薄层 |
| A8 晶洞与岩盐带 | `pod` | 晶洞外围伴生石英与稀疏稀有矿囊，尊重 `geode_rind` 保护 |
| A9 热液喷口 | `vein_swarm` / `pod` | 喷口烧结带外侧生成硫与热液细脉群，不破坏喷口核心 |
| 地表征兆与起步区保底 | 浅/中层全部原型 | ≥ 70% 主矿脉具露头/剖面窗口征兆，**假线索率 = 0%**；每 `1,024×1,024` 范围至少 1 处“铁 + 煤 + 灰岩/水”互距 `≤ 256` 格共位簇 |

---

## 六、待维护者确认与校准项

1. 7 类原型的体量区间、异形度与 `q` 壳层阈值（`250 / 520 / 820`）是否需要按实测区块耗时微调。
2. 采掘品位倍率（`0.75× / 1.00× / 1.50× / 2.00×`）在 S04 接入 330 微份微账本时的取整规则（向上/向下/余数累计）。
3. 第 4 节中标记 `†` 的 `ore_silver`、`ore_titanium`、`ore_iridium` 与 `cave_blocks_v2` 宿主岩回退策略（未登记时统一退回 `stone`/`deep_stone`/`limestone`/`sandstone`/`cooled_basalt`）。
