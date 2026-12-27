# 时代大工程（machine:era）

共 12 个任务。本文件由任务数据生成，不要手改。

| 任务 | 标题 | 前置 | 完成条件 | 奖励 |
| --- | --- | --- | --- | --- |
| machine:era_grid_insulators | 电网第一期：绝缘子和铁塔 | machine:ct_sign | contract:phase:era_electric:1 ×1 | rod_steel ×16 |
| machine:era_grid_transformers | 电网第二期：变压器 | machine:era_grid_insulators | contract:phase:era_electric:2 ×1 | 铜锭 ×32 |
| machine:era_grid_done | 区域电网合龙 | machine:era_grid_transformers | contract:done:era_electric ×1 | 玻璃 ×32 |
| machine:era_print_info | 加印信息图纸 | machine:era_grid_done | contract:done:era_plan_info_print ×1 | paper ×8 |
| machine:era_fab_chips | 晶圆厂第一期：合格芯片 | machine:era_grid_done | contract:phase:era_info:1 ×1 | circuit ×8 |
| machine:era_fab_masks | 晶圆厂第二期：掩模组 | machine:era_fab_chips | contract:phase:era_info:2 ×1 | 玻璃 ×48 |
| machine:era_fab_done | 晶圆厂投产 | machine:era_fab_masks | contract:done:era_info ×1 | cable_t4 ×16 |
| machine:era_reducer | 钨还原炉 | machine:era_fab_done | 放置 tungsten_reducer_t5 ×1 | tungsten_oxide ×16 |
| machine:era_station_cabins | 轨道站一期：舱段 | machine:era_fab_done | contract:phase:era_smart:1 ×1 | plate_titanium ×8 |
| machine:era_station_crew | 轨道站二期：机器人班组 | machine:era_station_cabins | contract:phase:era_smart:2 ×1 | gear_titanium ×4 |
| machine:era_station_done | 轨道站扩建完成 | machine:era_station_crew | contract:done:era_smart ×1 | plate_tungsten ×8 |
| machine:era_platinum | 铂熔炼炉 | machine:era_station_done | 放置 platinum_furnace_t6 ×1 | powder_platinum ×8 |
