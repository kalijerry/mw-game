# 储能（machine:power_storage）

共 7 个任务。本文件由任务数据生成，不要手改。

| 任务 | 标题 | 前置 | 完成条件 | 奖励 |
| --- | --- | --- | --- | --- |
| machine:array | 储能阵列 |  | 放置 storage_array_controller ×1；持有 array_cell_t3 或 array_cell_t4 或 array_cell_t5 或 array_cell_t6 或 array_cell_t7 ×4 | copper_plate ×8 |
| machine:pumped | 抽水蓄能 |  | 放置 pumped_station_controller_t2 ×1；放置 turbine_unit_t2 ×1 | iron_plate ×16 |
| machine:first_battery | 第一台储能 |  | 放置 battery ×1 | 铜锭 ×4 |
| machine:salt_store | 熔盐过夜 | machine:battery_bank、machine:flywheel | 放置 salt_heat_store_t3 ×1 | ingot_steel ×6 |
| machine:fuel_cell | 燃料电池 | machine:array | 放置 fuel_cell_controller_t3 ×1；持有 fuel_cell_stack_t3 或 fuel_cell_stack_t4 ×1 | 经验 50 |
| machine:battery_bank | 储能柜组 | machine:first_battery | 放置 battery_t2 或 battery_t3 ×2 | iron_plate ×8 |
| machine:flywheel | 飞轮顶峰值 | machine:first_battery | 放置 flywheel_t2 ×1 | 铁锭 ×8 |
