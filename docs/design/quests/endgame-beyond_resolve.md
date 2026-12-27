# 解析与重构（endgame:beyond_resolve）

共 27 个任务。本文件由任务数据生成，不要手改。

| 任务 | 标题 | 前置 | 完成条件 | 奖励 |
| --- | --- | --- | --- | --- |
| endgame:res_drill | 取芯工具 |  | 持有 core_drill_t1 或 core_drill_t2 或 core_drill_t3 或 core_drill_t4 或 core_drill_t5 或 core_drill_t6 或 core_drill_t7 ×1 | 火把 ×16 |
| endgame:res_shell | 搭炉体 |  | 放置 resolver_controller_t3 ×1；放置 resolver_shell_t3 ×5 | plate_steel ×4 |
| endgame:res_gas | 配制工质 |  | 放置 resolver_medium_mixer ×1 | iron_plate ×4 |
| endgame:res_sample | 一钻三份 | endgame:res_drill | 持有 region_sample_t1 或 region_sample_t2 或 region_sample_t3 或 region_sample_t4 或 region_sample_t5 或 region_sample_t6 或 region_sample_t7 ×3 | 玻璃 ×4 |
| endgame:res_ports | 样本与产物分流 | endgame:res_shell | 放置 resolver_sample_port ×1；放置 resolver_output_port ×1 | wire ×8 |
| endgame:res_vent | 分开冷热回路 | endgame:res_gas | 放置 resolver_medium_in ×1；放置 resolver_medium_out ×1 | cable_t3 ×2 |
| endgame:res_power | 持续供电 | endgame:res_shell | 放置 resolver_energy_port_t3 或 resolver_energy_port_t4 或 resolver_energy_port_t5 或 resolver_energy_port_t6 或 resolver_energy_port_t7 ×1 | wire ×8 |
| endgame:res_compress | 压缩环 | endgame:res_shell | 放置 resolver_compress_ring_t1 或 resolver_compress_ring_t2 或 resolver_compress_ring_t3 ×1 | 玻璃 ×4 |
| endgame:res_case | 封存副本 | endgame:res_sample | 持有 sample_case ×4 | iron_plate ×2 |
| endgame:res_lag | 缩短周期（可选） | endgame:res_power | 持有 resolver_lag_ring_t1 或 resolver_lag_ring_t2 或 resolver_lag_ring_t3 ×1 | cable_t3 ×2 |
| endgame:res_stable | 提高回收率（可选） | endgame:res_vent | 持有 resolver_stab_ring_t1 或 resolver_stab_ring_t2 或 resolver_stab_ring_t3 ×1 | iron_plate ×4 |
| endgame:res_stamp | 按族刻印 | endgame:res_case | 持有 dense_atlas_stamp_base_metal 或 dense_atlas_stamp_rare_metal 或 dense_atlas_stamp_crystal 或 dense_atlas_stamp_mineral 或 dense_atlas_stamp_polymer 或 dense_atlas_stamp_energy ×8 | wire ×4 |
| endgame:res_mark | 首批星痕 | endgame:res_sample、endgame:res_ports、endgame:res_vent、endgame:res_power、endgame:res_compress | 持有 star_mark_crystal ×1 | powder_quartz ×4 |
| endgame:res_walk | 检修走道（可选） | endgame:res_mark | 放置 deco_resolver_walkway ×8；放置 deco_resolver_pillar ×2 | 火把 ×8 |
| endgame:res_stock | 轮换样本 | endgame:res_sample | 持有 region_sample_t1 ×1；持有 region_sample_t2 ×1；持有 region_sample_t3 ×1 | 玻璃 ×4 |
| endgame:res_archive | 归档深层样本 | endgame:res_case | 持有 resolver_sample_archive ×1 | 玻璃 ×4 |
| endgame:res_frame | 收集阵列骨架 | endgame:res_case | 持有 particle_array_shell ×4 | wire ×8 |
| endgame:res_restore | 小批重构 | endgame:res_mark、endgame:res_stamp | 交付 ingot_nickel 或 ingot_platinum 或 ingot_silver 或 ingot_chromium 或 ingot_titanium 或 ingot_tungsten ×8 | plate_steel ×4 |
| endgame:res_sort | 分拣备件 | endgame:res_ports | 持有 resolver_output_sorter ×1 | wire ×4 |
| endgame:res_atlas | 致密图鉴 | endgame:res_archive、endgame:res_mark | 持有 dense_atlas_terminal ×1 | wire ×4 |
| endgame:res_cell | 捕获微粒 | endgame:res_frame | 持有 particle_array_cell ×2 | cable_t3 ×4 |
| endgame:res_return | 阵列热交换 | endgame:res_frame、endgame:res_vent | 持有 particle_array_output ×1 | plate_titanium ×2 |
| endgame:res_parallel | 并行运算 | endgame:res_atlas、endgame:res_sort | 持有 resolver_parallel_unit ×1 | plate_steel ×4 |
| endgame:res_display | 六族展墙（可选） | endgame:res_stamp | 持有 dense_atlas_stamp_base_metal ×1；持有 dense_atlas_stamp_rare_metal ×1；持有 dense_atlas_stamp_crystal ×1；持有 dense_atlas_stamp_mineral ×1；持有 dense_atlas_stamp_polymer ×1；持有 dense_atlas_stamp_energy ×1；放置 deco_dense_atlas_wall ×1；放置 deco_dense_core_pedestal ×1 | 玻璃 ×4 |
| endgame:res_array | 整装阵列 | endgame:res_parallel、endgame:res_cell、endgame:res_return | 持有 particle_array_controller ×1 | wire ×4 |
| endgame:res_bulk | 大批重构（可选） | endgame:res_array、endgame:res_restore | 交付 ingot_nickel 或 ingot_platinum 或 ingot_silver 或 ingot_chromium 或 ingot_titanium 或 ingot_tungsten ×64 | 玻璃 ×8 |
| endgame:res_museum | 阵列展区（可选） | endgame:res_display、endgame:res_cell | 放置 deco_particle_dish ×1；放置 deco_vault_core_model ×1；放置 deco_medal_case ×1 | 玻璃 ×4 |
