# 黑启动（machine:power_restart）

共 8 个任务。本文件由任务数据生成，不要手改。

| 任务 | 标题 | 前置 | 完成条件 | 奖励 |
| --- | --- | --- | --- | --- |
| machine:restart_build | 造分区开关 |  | 持有 zone_breaker ×1 | cable_t2 ×16 |
| machine:restart_source | 起步电源 | machine:restart_meter | 放置 generator_t2 ×1 | 齿轮 ×32 |
| machine:restart_place | 装到支路口 | machine:restart_build | 放置 zone_breaker ×1 | 齿轮 ×16 |
| machine:restart_store | 备一柜电 | machine:restart_source | 放置 battery_t2 ×1 | iron_plate ×48 |
| machine:restart_zones | 四个区 | machine:restart_place | 交付 zone_breaker ×4 | iron_plate ×32 |
| machine:restart_isolate | 检修段 | machine:restart_store | 放置 grid_switch ×1 | cable_t2 ×48 |
| machine:restart_meter | 看得见缺口 | machine:restart_zones | 放置 grid_meter ×1 | cable_t2 ×32 |
| machine:restart_oneway | 备用网不倒灌 | machine:restart_isolate | 放置 grid_diode ×1 | 齿轮 ×48 |
