# 时代大工程（machine:era）

共 18 个任务。本文件由任务数据生成，不要手改。

| 任务 | 标题 | 前置 | 完成条件 | 奖励 |
| --- | --- | --- | --- | --- |
| machine:era_grid_insulators | 电网第一期：绝缘子和铁塔 | machine:ct_sign | contract:phase:era_electric:1 ×1 | rod_steel ×16 |
| machine:era_steam_boiler | 动力站第一期：锅炉房 | machine:ct_sign | contract:phase:era_steam:1 ×1 | firebrick ×32 |
| machine:era_grid_transformers | 电网第二期：变压器 | machine:era_grid_insulators | contract:phase:era_electric:2 ×1 | 铜锭 ×32 |
| machine:era_steam_engines | 动力站第二期：机房 | machine:era_steam_boiler | contract:phase:era_steam:2 ×1 |  |
| machine:era_grid_done | 区域电网合龙 | machine:era_grid_transformers | contract:done:era_electric ×1 | 玻璃 ×32 |
| machine:era_print_info | 加印信息图纸 | machine:era_grid_done | contract:done:era_plan_info_print ×1 | paper ×8 |
| machine:era_steam_done | 蒸汽动力站落成 | machine:era_steam_engines | contract:done:era_steam ×1 | plate_brass ×16 |
| machine:era_fab_chips | 晶圆厂第一期：水和真空 | machine:era_grid_done | contract:phase:era_info:1 ×1 | circuit ×8 |
| machine:era_cable_winder | 装一台绕缆机 | machine:era_steam_done | 持有 cable_winder ×1 | wire ×16 |
| machine:era_print_electric | 加印电气图纸 | machine:era_steam_done | contract:done:era_plan_electric_print ×1 | paper ×8 |
| machine:era_fab_masks | 晶圆厂第二期：光学和芯片 | machine:era_fab_chips | contract:phase:era_info:2 ×1 | 玻璃 ×48 |
| machine:era_first_cable | 第一批电缆 | machine:era_cable_winder | 持有 cable ×32 |  |
| machine:era_fab_done | 晶圆厂投产 | machine:era_fab_masks | contract:done:era_info ×1 | cable_t4 ×16 |
| machine:era_reducer | 钨还原炉 | machine:era_fab_done | 放置 tungsten_reducer_t5 ×1 | tungsten_oxide ×16 |
| machine:era_station_cabins | 轨道站一期：枢纽和供电舱 | machine:era_fab_done | contract:phase:era_smart:1 ×1 | plate_titanium ×8 |
| machine:era_station_crew | 轨道站二期：机器人班组 | machine:era_station_cabins | contract:phase:era_smart:2 ×1 | gear_titanium ×4 |
| machine:era_fuser | 星铂熔接炉 | machine:era_station_done | 放置 star_fuser_t7 ×1 | plate_platinum ×8 |
| machine:era_station_done | 轨道站扩建完成 | machine:era_station_crew | contract:done:era_smart ×1 | plate_tungsten ×8 |
