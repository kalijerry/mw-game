# 轨道采矿（machine:orbit）

共 25 个任务。本文件由任务数据生成，不要手改。

| 任务 | 标题 | 前置 | 完成条件 | 奖励 |
| --- | --- | --- | --- | --- |
| machine:orbit_probe | 勘测探头 |  | 持有 survey_probe ×1 | ic_g3 ×1 |
| machine:orbit_drill | 钻头 |  | 持有 drill_bit ×1 | ingot_tungsten ×4 |
| machine:orbit_drone | 采集无人机 |  | 持有 vehicle_drone ×4 | ic_g3 ×2 |
| machine:orbit_shuttle_shell | 地表往返梭 |  | 持有 station_shuttle ×2 | plate_titanium ×4 |
| machine:orbit_fuel | 轨道站燃料 |  | 持有 station_fuel ×4 | propellant_can ×2 |
| machine:orbit_survey_rocket | 勘测火箭 | machine:orbit_probe | 持有 rocket_survey ×1 | propellant_can ×4 |
| machine:orbit_shuttle | 加好燃料 | machine:orbit_shuttle_shell、machine:orbit_fuel | 持有 vehicle_shuttle ×2 | station_fuel ×2 |
| machine:orbit_chart_a | 金属质矿团 | machine:orbit_survey_rocket | 持有 clump_chart_a ×1 | 经验 20 |
| machine:orbit_chart_b | 硅质矿团 | machine:orbit_survey_rocket | 持有 clump_chart_b ×1 | 经验 20 |
| machine:orbit_chart_c | 碳质矿团 | machine:orbit_survey_rocket | 持有 clump_chart_c ×1 | 经验 20 |
| machine:orbit_chart_d | 冰质矿团 | machine:orbit_survey_rocket | 持有 clump_chart_d ×1 | 经验 20 |
| machine:orbit_miner | 第一枚采矿火箭 | machine:orbit_chart_a、machine:orbit_chart_b、machine:orbit_chart_c、machine:orbit_chart_d | 持有 rocket_miner_a 或 rocket_miner_b 或 rocket_miner_c 或 rocket_miner_d ×1 | drill_bit ×1 |
| machine:orbit_first_batch | 第一批矿 | machine:orbit_miner | 持有 ore_chunk_clump_a 或 ore_chunk_clump_b 或 ore_chunk_clump_c 或 ore_chunk_clump_d ×32 | vehicle_drone ×1 |
| machine:orbit_refit | 检修无人机 | machine:orbit_first_batch | 持有 vehicle_drone_used ×4 | ic_g3 ×2 |
| machine:orbit_mat_a | 金属质材料 | machine:orbit_first_batch、machine:orbit_chart_a | 持有 mat_clump_a ×8 | 经验 30 |
| machine:orbit_silicon | 硅晶锭 | machine:orbit_first_batch、machine:orbit_chart_b | 交付 boule_silicon ×32 | vehicle_drone ×2 |
| machine:orbit_carbon | 碳粉 | machine:orbit_first_batch、machine:orbit_chart_c | 交付 powder_carbon ×128 | drill_bit ×1 |
| machine:orbit_ice_fuel | 冰里的燃料 | machine:orbit_first_batch、machine:orbit_chart_d | 交付 station_fuel ×32 | vehicle_shuttle ×1 |
| machine:orbit_platinum | 天上的铂 | machine:orbit_mat_a | 交付 powder_platinum ×16 | mat_thruster_alloy ×2 |
| machine:orbit_alloy | 推进合金 | machine:orbit_mat_a | 交付 mat_thruster_alloy ×16 | drill_bit ×2 |
| machine:orbit_heavy_drill | 重型钻头 | machine:orbit_alloy、machine:orbit_drill | 持有 drill_bit_heavy ×1 | mat_thruster_alloy ×2 |
| machine:orbit_loop | 回收闭环 | machine:orbit_refit、machine:orbit_miner | 交付 vehicle_shuttle ×8；交付 vehicle_drone ×16 | station_shuttle ×2 |
| machine:orbit_processing | 矿团加工线 | machine:orbit_platinum、machine:orbit_silicon、machine:orbit_carbon、machine:orbit_ice_fuel | 交付 mat_clump_a ×64；交付 mat_clump_b ×64；交付 mat_clump_c ×64；交付 mat_clump_d ×64 | vehicle_drone ×4 |
| machine:orbit_heavy_miner | 重钻采矿火箭 | machine:orbit_heavy_drill | 持有 rocket_miner_a_heavy 或 rocket_miner_b_heavy 或 rocket_miner_c_heavy 或 rocket_miner_d_heavy ×1 | drill_bit_heavy ×1 |
| machine:orbit_fleet | 轨道矿场 | machine:orbit_loop、machine:orbit_processing、machine:orbit_heavy_miner | 交付 ore_chunk_clump_a ×512；交付 ore_chunk_clump_b ×512；交付 ore_chunk_clump_c ×512；交付 ore_chunk_clump_d ×512 | drill_bit_heavy ×4 |
