# 看地方发电（machine:site_power）

共 15 个任务。本文件由任务数据生成，不要手改。

| 任务 | 标题 | 前置 | 完成条件 | 奖励 |
| --- | --- | --- | --- | --- |
| machine:site_tidal_build | 造潮汐机 |  | 持有 tidal_turbine_t2 ×1 | cable_t2 ×16 |
| machine:site_vent_find | 寻找喷气孔 |  | 持有 geothermal_well_t1 ×1 | cable_t1 ×16 |
| machine:site_heat_build | 余热回收机 |  | 持有 heat_recovery_t2 ×1 | 齿轮 ×16 |
| machine:site_supply_tidal | 给海边送料 | machine:site_tidal_array | 交付 cable_t2 ×32；交付 齿轮 ×32 | circuit ×16 |
| machine:site_tidal_place | 海边下水 | machine:site_tidal_build | 放置 tidal_turbine_t2 ×1 | 齿轮 ×16 |
| machine:site_vent_well | 架在喷气孔上 | machine:site_vent_find | 交付 cable_t1 ×16 | 铜锭 ×32 |
| machine:site_heat_place | 贴墙回收 | machine:site_heat_build | 放置 heat_recovery_t2 ×1 | 铜锭 ×32 |
| machine:site_supply_vent | 给蒸林送料 | machine:site_vent_station | 交付 wire ×64；交付 iron_plate ×64 | circuit ×16 |
| machine:site_tidal_array | 潮汐阵 | machine:site_tidal_place | 交付 tidal_turbine_t2 ×3 | cable_t2 ×32 |
| machine:site_vent_reinject | 回灌 | machine:site_vent_well | 持有 水桶 ×1；持有 geothermal_well_t1 ×2 | iron_plate ×32 |
| machine:site_heat_line | 一线四收 | machine:site_heat_place | 交付 heat_recovery_t2 ×3 | circuit ×16 |
| machine:site_supply_line | 产线扩建 | machine:site_heat_line | 交付 circuit ×32；交付 传动轴 ×32 | 齿轮 ×32 |
| machine:site_tidal_buffer | 平潮储能 | machine:site_tidal_array | 持有 battery_t2 或 battery_t3 ×2 | iron_plate ×32 |
| machine:site_vent_station | 蒸林电站 | machine:site_vent_reinject | 交付 geothermal_well_t1 ×3 | cable_t2 ×32 |
| machine:site_all | 看地方发电 | machine:site_tidal_array、machine:site_vent_station、machine:site_heat_line | 交付 cable_t3 ×64 | cable_t3 ×32 |
