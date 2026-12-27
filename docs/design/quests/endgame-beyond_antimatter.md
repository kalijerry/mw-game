# 反物质（endgame:beyond_antimatter）

共 13 个任务。本文件由任务数据生成，不要手改。

| 任务 | 标题 | 前置 | 完成条件 | 奖励 |
| --- | --- | --- | --- | --- |
| endgame:anti_target | 打靶机 | machine:beam_source | 放置 antimatter_target ×1 | plate_steel ×16 |
| endgame:anti_trap | 小磁阱 | endgame:anti_target | 放置 antimatter_trap_small ×1 | plate_steel ×16 |
| endgame:anti_cold | 阱体深冷 | endgame:anti_trap | 放置 cryo_pipe_vacuum ×4 | linkage ×8 |
| endgame:anti_power | 两路供电 | endgame:anti_trap | 放置 plant_power ×2 | linkage ×8 |
| endgame:anti_reading | 看存量 | endgame:anti_cold、endgame:anti_power | 确认 | 经验 30 |
| endgame:anti_large | 大磁阱 | endgame:anti_reading | 放置 antimatter_trap_large ×1 | plate_steel ×32 |
| endgame:anti_drill | 断电演练 | endgame:anti_reading | 确认 | 经验 30 |
| endgame:anti_dock | 装瓶发车 | endgame:anti_large | 放置 antimatter_dock ×1 | plate_steel ×16 |
| endgame:anti_spark_trap | 炉边备料 | endgame:anti_large、endgame:cycle_core | 确认 | powder_coal ×16 |
| endgame:anti_port | 起航控制台备料 | endgame:anti_large | 确认 | linkage ×8 |
| endgame:anti_route | 两头接上 | endgame:anti_dock | 确认 | linkage ×8 |
| endgame:anti_spark | 反物质点火 | endgame:anti_spark_trap | 确认 | powder_coal ×16 |
| endgame:anti_freight | 快班货舱 | endgame:anti_port | voyage:cargo_landed ×1200 | 经验 60 |
