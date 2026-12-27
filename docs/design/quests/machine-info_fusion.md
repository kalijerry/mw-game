# 聚变点火（machine:info_fusion）

共 12 个任务。本文件由任务数据生成，不要手改。

| 任务 | 标题 | 前置 | 完成条件 | 奖励 |
| --- | --- | --- | --- | --- |
| machine:feed_b | 乙聚变料 | machine:ti_plate | 放置 chem_controller_t2 或 chem_controller_t3 或 chem_controller_t4 或 chem_controller_t5 ×1 | 黏土 ×32 |
| machine:magnets | 约束磁体 | machine:ti_drive、machine:tester | 持有 fusion_magnet_t5 ×4 | plate_titanium ×16 |
| machine:cable5 | 五档电缆 | machine:ti_plate | 持有 cable_t5 ×64 | plate_titanium ×8 |
| machine:segments | 环体段 | machine:magnets | 持有 fusion_ring_segment_t5 ×8 | gear_titanium ×16 |
| machine:ring | 聚变环 | machine:segments | 放置 fusion_ring_controller_t5 ×1 | rod_titanium ×16 |
| machine:ports | 料口与等离子口 | machine:ring | 放置 fusion_fuel_port_t5 ×2；放置 fusion_plasma_port_t5 ×1 | pipe ×16 |
| machine:prime | 启动储能（可选） | machine:ring | 放置 storage_array_controller ×1；持有 array_cell_t5 ×4 | plate_titanium ×8 |
| machine:li_target | 压几块锂靶 | machine:ports | 持有 lithium_target ×8 | 黏土 ×32 |
| machine:plasma_turbine | 等离子涡轮 | machine:ports | 放置 plasma_turbine_controller_t5 ×1 | pipe ×16 |
| machine:li_breed | 让环自己养氚 | machine:li_target | 机器产出 fusion_feed_b 8000 毫升 | lithium_target ×4 |
| machine:turbine_shell | 涡轮外壳 | machine:plasma_turbine | 放置 plasma_turbine_casing_t5 ×16 | gear_titanium ×8 |
| machine:energy_out | 出力口 | machine:plasma_turbine | 放置 energy_port_t5_w1 或 energy_port_t5_w2 或 energy_port_t5_w4 ×2 | cable_t5 ×8 |
