# 多级选矿（machine:ore_routes）

共 8 个任务。本文件由任务数据生成，不要手改。

| 任务 | 标题 | 前置 | 完成条件 | 奖励 |
| --- | --- | --- | --- | --- |
| machine:route_reagent | 浮选药剂 |  | 持有 flotation_reagent ×16 | 木炭 ×16 |
| machine:route_magnet | 磁选 |  | 放置 separator_t3 ×1 | 齿轮 ×8 |
| machine:route_float | 浮选机 | machine:route_reagent | 放置 flotation_t3 ×1 | flotation_reagent ×16 |
| machine:route_heat | 热离心 | machine:route_magnet | 持有 concentrate_nickel 或 concentrate_zinc ×64 | 经验 60 |
| machine:route_first | 三选一 | machine:route_float、machine:route_magnet | 持有 concentrate_iron 或 concentrate_copper 或 concentrate_tin ×64 | 煤块 ×32 |
| machine:route_smelt | 熔精矿的烟尘 | machine:route_first | 持有 soot ×32 | 经验 40 |
| machine:route_precious | 贵矿精选 | machine:route_first | 持有 concentrate_gold 或 concentrate_silver ×32 | flotation_reagent ×32 |
| machine:route_supply | 精矿供货 | machine:route_first | 交付 concentrate_iron 或 concentrate_copper ×256 | 煤块 ×64 |
