# 裂变与后处理（machine:power_nuclear）

共 7 个任务。本文件由任务数据生成，不要手改。

| 任务 | 标题 | 前置 | 完成条件 | 奖励 |
| --- | --- | --- | --- | --- |
<<<<<<< HEAD
| machine:fission_core | 裂变堆芯 |  | 放置 fission_core_controller_t3 ×1 | 经验 40 |
| machine:steam_loop | 堆热产汽 | machine:fission_core | 放置 fission_heat_sink ×4；放置 turbine_controller_t3 ×1 | 经验 40 |
| machine:enriched | 富集燃料堆 | machine:fission_core | 放置 enriched_reactor_controller_t4 ×1 | 经验 80 |
| machine:pool_core | 池式大堆芯 | machine:steam_loop | 放置 pool_core_controller_t6 ×1 | 经验 80 |
| machine:fuel_basin | 乏燃料水池 | machine:pool_core | 放置 fuel_basin_controller_t6 ×1 | 经验 40 |
=======
| machine:fission_core | 裂变堆芯 |  | 放置 fission_core_controller_t3 ×1 | ingot_steel ×8 |
| machine:steam_loop | 堆热产汽 | machine:fission_core | 放置 fission_heat_sink ×4；放置 turbine_controller_t3 ×1 | ingot_steel ×8 |
| machine:enriched | 富集燃料堆 | machine:fission_core | 放置 enriched_reactor_controller_t4 ×1 | 经验 80 |
| machine:pool_core | 池式大堆芯 | machine:steam_loop | 放置 pool_core_controller_t6 ×1 | ingot_steel ×16 |
| machine:fuel_basin | 乏燃料水池 | machine:pool_core | 放置 fuel_basin_controller_t6 ×1 | ingot_lead ×8 |
>>>>>>> origin/main
| machine:grand_turbine | 整机汽轮机组 | machine:pool_core | 放置 grand_turbine_controller_t6 ×1 | 经验 80 |
| machine:dry_store | 干式贮存 | machine:fuel_basin | 放置 dry_store_controller_t6 ×1 | 经验 40 |
