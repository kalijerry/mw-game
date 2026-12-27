# 聚变点火（machine:info_fusion）

共 14 个任务。本文件由任务数据生成，不要手改。

| 任务 | 标题 | 前置 | 完成条件 | 奖励 |
| --- | --- | --- | --- | --- |
| machine:heavy_water | 重水 | machine:ti_plate | 放置 electrolyzer_t4 ×1 | plate_titanium ×8 |
| machine:magnets | 约束磁体 | machine:ti_drive、machine:board5 | 持有 fusion_magnet_t5 ×4 | plate_titanium ×16 |
| machine:cable5 | 五档电缆 | machine:ti_plate | 持有 cable_t5 ×64 | plate_titanium ×8 |
| machine:feed_b | 乙聚变料 | machine:heavy_water | 放置 chem_controller_t2 或 chem_controller_t3 或 chem_controller_t4 或 chem_controller_t5 ×1 | 黏土 ×32 |
| machine:segments | 环体段 | machine:magnets | 持有 fusion_ring_segment_t5 ×8 | gear_titanium ×16 |
| machine:brine_li | 锂卤水 | machine:heavy_water | 放置 electrolyzer_t4 ×2 | 黏土 ×16 |
| machine:ring | 聚变环 | machine:segments | 放置 fusion_ring_controller_t5 ×1 | rod_titanium ×16 |
| machine:ports | 料口与等离子口 | machine:ring | 放置 fusion_fuel_port_t5 ×2；放置 fusion_plasma_port_t5 ×1 | pipe ×16 |
| machine:prime | 启动储能（可选） | machine:ring | 放置 storage_array_controller ×1；持有 array_cell_t5 ×4 | plate_titanium ×8 |
| machine:plasma_turbine | 等离子涡轮 | machine:ports | 放置 plasma_turbine_controller_t5 ×1 | pipe ×16 |
| machine:cooled | 冷却等离子见用 | machine:plasma_turbine | 持有 casing_t6 ×1 | plate_tungsten ×8 |
| machine:turbine_shell | 涡轮外壳 | machine:plasma_turbine | 放置 plasma_turbine_casing_t5 ×16 | gear_titanium ×8 |
| machine:energy_out | 出力口 | machine:plasma_turbine | 放置 energy_port_t5_w1 或 energy_port_t5_w2 或 energy_port_t5_w4 ×2 | cable_t5 ×8 |
| machine:casing6_stock | 智能时代备料 | machine:cooled | 交付 casing_t6 ×8 | plate_tungsten ×16 |
