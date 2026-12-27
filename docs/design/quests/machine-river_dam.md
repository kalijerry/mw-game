# 河坝水电（machine:river_dam）

共 14 个任务。本文件由任务数据生成，不要手改。

| 任务 | 标题 | 前置 | 完成条件 | 奖励 |
| --- | --- | --- | --- | --- |
| machine:river_gauge_build | 造水位计 |  | 持有 reservoir_gauge ×1 | cable_t2 ×16 |
| machine:river_wall_first | 备坝体 | machine:river_gauge_build | 持有 dam_wall_block ×8 | 齿轮 ×16 |
| machine:river_gauge_place | 定坝址 | machine:river_wall_first | 放置 reservoir_gauge ×1 | iron_plate ×32 |
| machine:river_long_dam | 长坝 | machine:river_wall_place | 交付 dam_wall_block ×32 | iron_plate ×64 |
| machine:river_wall_place | 砌坝 | machine:river_gauge_place | 放置 dam_wall_block ×1 | 铜锭 ×32 |
| machine:river_dry_season | 过枯水期 | machine:river_long_dam | 持有 battery_t2 或 battery_t3 ×2 | cable_t2 ×32 |
| machine:river_turbine_place | 装水轮机 | machine:river_wall_place | 放置 turbine_unit_t2 ×1 | cable_t2 ×32 |
| machine:river_cascade_gauge | 下游第二级 | machine:river_turbine_row | 交付 reservoir_gauge ×1 | circuit ×16 |
| machine:river_line_out | 送电出山 | machine:river_turbine_place | 交付 cable_t2 ×128 | 齿轮 ×32 |
| machine:river_turbine_row | 加机组 | machine:river_turbine_place | 交付 turbine_unit_t2 ×3 | 齿轮 ×32 |
| machine:river_cascade_wall | 下游筑坝 | machine:river_cascade_gauge | 持有 细沙 ×64；持有 碎石 ×128 | circuit ×16 |
| machine:river_spares | 备件仓 | machine:river_line_out | 交付 齿轮 ×64；交付 iron_plate ×64 | circuit ×16 |
| machine:river_cascade_units | 梯级出力 | machine:river_cascade_wall | 放置 cable_t3 ×1 | circuit ×32 |
| machine:river_all | 梯级水电 | machine:river_cascade_units、machine:river_dry_season、machine:river_spares | 交付 cable_t3 ×96 | cable_t4 ×16 |
