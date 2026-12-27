# 电气时代：铝（machine:electric_aluminum）

共 11 个任务。本文件由任务数据生成，不要手改。

| 任务 | 标题 | 前置 | 完成条件 | 奖励 |
| --- | --- | --- | --- | --- |
| machine:bauxite | 铝土矿 |  | 持有 ore_bauxite ×64 | 石灰岩 ×8 |
| machine:digester | 碱法溶出 | machine:bauxite | 放置 mixer_t2 ×1 | lye ×4 |
| machine:alumina | 煅烧氧化铝 | machine:digester | 持有 alumina ×16 | coke ×8 |
| machine:potline | 熔盐电解 | machine:alumina | 放置 electrolyzer_t3 ×1 | alumina ×8 |
| machine:ingot | 第一批铝锭 | machine:potline | 持有 ingot_aluminum ×16 | coke ×8 |
| machine:potroom | 并排电解 | machine:potline | 放置 electrolyzer_t3 ×3 | alumina ×16 |
| machine:tube | 铝管（可选） | machine:ingot | 持有 tube_aluminum ×8 | 经验 30 |
| machine:plate | 铝板 | machine:ingot | 持有 plate_aluminum ×32 | 经验 30 |
| machine:wire | 铝导线（可选） | machine:ingot | 持有 wire_aluminum ×32 | 经验 30 |
| machine:shipment | 整批铝锭 | machine:plate | 交付 ingot_aluminum ×128 | coke ×32 |
| machine:supply | 铝板常供（可选） | machine:shipment | 交付 plate_aluminum ×64 | lye ×8 |
