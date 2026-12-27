# 前体活化与残液回收（endgame:beyond_forge_recovery）

共 32 个任务。本文件由任务数据生成，不要手改。

| 任务 | 标题 | 前置 | 完成条件 | 奖励 |
| --- | --- | --- | --- | --- |
| endgame:cycle_flask | 封住瓶口 | endgame:brewer | 持有 catalyst_hand_flask ×2 | 玻璃 ×2 |
| endgame:cycle_lining | 包围线圈 | endgame:catalyst_controller | 放置 catalyst_forge_shell ×5 | 玻璃 ×2 |
| endgame:cycle_preview | 订单面板 | endgame:catalyst_forms | 持有 catalyst_forge_preview_panel ×1 | 玻璃 ×2 |
| endgame:cycle_grind | 原初细磨 | endgame:primal | 持有 primal_alloy_tiny_dust ×9 | powder_sulfur ×2 |
| endgame:cycle_shaft | 支架下料 | endgame:primal | 持有 primal_alloy_rod ×4 | 经验 30 |
| endgame:cycle_charge | 硫粉活化 | endgame:cycle_flask | 持有 catalyst_precursor_t4 ×2；机器产出 catalyst_fluid_t6 500 毫升 | red_crystal ×2 |
| endgame:cycle_stock | 干料分流 | endgame:cycle_lining | 放置 catalyst_forge_item_in ×1；放置 catalyst_forge_item_out ×1 | 玻璃 ×2 |
| endgame:cycle_powder | 单元粉坯 | endgame:cycle_grind | 持有 primal_alloy_dust ×1；持有 stellar_alloy_plate ×2 | brick ×2 |
| endgame:cycle_plate | 陶粉淬板 | endgame:cycle_grind、endgame:cycle_ash_mix | 持有 primal_alloy_plate ×2 | brick ×2 |
| endgame:cycle_ring_core | 环心配重 | endgame:cycle_shaft、endgame:cycle_mill | 持有 primal_ring_core ×1 | brick ×2 |
| endgame:cycle_boost | 赤晶改性 | endgame:cycle_charge | 持有 catalyst_precursor_t5 ×1 | red_crystal ×2 |
| endgame:cycle_mesh | 稳定传动 | endgame:cycle_shaft、endgame:cycle_plate | 持有 primal_alloy_gear ×2；持有 primal_alloy_wire ×4 | brick ×2 |
| endgame:cycle_pipe | 汇聚歧管 | endgame:cycle_plate | 持有 primal_alloy_tube ×2；持有 primal_alloy_plate ×2 | powder_sulfur ×2 |
| endgame:cycle_cell | 单元芯 | endgame:cycle_powder、endgame:casing_t7 | 持有 primal_cell_core ×1 | 经验 30 |
| endgame:cycle_direct | 满批调配 | endgame:cycle_boost | 持有 catalyst_precursor_t6 ×1；持有 tube_resin ×1；机器产出 catalyst_fluid_t6 1000 毫升 | red_crystal ×2 |
| endgame:cycle_stable | 稳定芯 | endgame:cycle_mesh | 持有 primal_stabilizer_core ×1 | brick ×2 |
| endgame:cycle_collector | 汇聚芯 | endgame:cycle_pipe、endgame:converge | 持有 primal_converge_core ×1 | 经验 30 |
| endgame:cycle_buffer | 调配缓冲 | endgame:cycle_direct | 放置 catalyst_tank ×1 | red_crystal ×2 |
| endgame:cycle_high | 微粒晋级 | endgame:cycle_direct、endgame:coil_t7 | 持有 catalyst_precursor_t7 ×1；持有 stellar_particle ×1；机器产出 catalyst_fluid_t7 1000 毫升 | red_crystal ×2 |
| endgame:cycle_spare | 汇聚检修件（可选） | endgame:cycle_collector、endgame:cycle_stable | 交付 primal_alloy_tube ×2；交付 primal_alloy_gear ×2 | 经验 30 |
| endgame:cycle_kit | 合成舱内件 | endgame:cycle_cell、endgame:cycle_collector、endgame:cycle_stable、endgame:cycle_ring_core | 持有 primal_ring_core ×1；持有 primal_stabilizer_core ×1；持有 primal_converge_core ×1；持有 primal_cell_core ×1 | brick ×2 |
| endgame:cycle_wet | 回收管口 | endgame:cycle_lining、endgame:cycle_buffer | 放置 catalyst_forge_catalyst_in ×1；放置 catalyst_forge_residue_out ×1 | red_crystal ×2 |
| endgame:cycle_remelt | 贵金属重铸 | endgame:cycle_high | 持有 dense_core_iron ×1；持有 dense_core_copper ×1；持有 dense_core_nickel ×1；持有 ingot_platinum ×2；持有 catalyst_alloy_ingot ×4 | powder_sulfur ×2 |
| endgame:cycle_base | 六核配方 | endgame:cycle_high、endgame:stellar | 持有 dense_core_iron ×1；持有 dense_core_gold ×1；持有 dense_core_quartz ×1；持有 dense_core_sulfur ×1；持有 dense_core_resin ×1；持有 dense_core_coal ×1；持有 stellar_alloy_ingot ×4 | red_crystal ×2 |
| endgame:cycle_power | 炉底供能 | endgame:cycle_stock、endgame:cycle_wet | 放置 catalyst_forge_energy_port_t6 ×1 | powder_sulfur ×2 |
| endgame:cycle_valve | 分离中毒残液 | endgame:catalyst_forms、endgame:cycle_wet | 放置 catalyst_drain_valve ×1；机器产出 catalyst_residue_t6 100 毫升 | red_crystal ×2 |
| endgame:cycle_ratio | 钨钛镍试炉 | endgame:cycle_power、endgame:coil_t6 | 持有 ingot_tungsten ×4；持有 ingot_titanium ×4；持有 ingot_nickel ×2 | red_crystal ×2 |
| endgame:cycle_loop | 外置回流 | endgame:cycle_valve、endgame:regenerator | 持有 catalyst_tank ×1；持有 catalyst_regenerator ×1；持有 catalyst_drain_valve ×1；机器产出 catalyst_fluid_t6 900 毫升 | powder_sulfur ×2 |
| endgame:cycle_sulfur | 节料硫炼 | endgame:cycle_high、endgame:cycle_valve、endgame:cycle_boost、endgame:cycle_mill | 持有 stellar_alloy_dust ×3；持有 dense_core_sulfur ×2；持有 dense_core_nickel ×1；持有 catalyst_precursor_t5 ×1 | red_crystal ×2 |
| endgame:cycle_dense | 镍核扩产 | endgame:cycle_ratio | 持有 dense_core_nickel ×1；持有 ingot_chromium ×4；持有 ingot_steel ×4；持有 ingot_platinum ×1 | red_crystal ×2 |
| endgame:cycle_purge | 补足回流损耗 | endgame:cycle_sulfur、endgame:cycle_loop | 交付 catalyst_precursor_t7 ×7 | 经验 30 |
| endgame:cycle_reserve | 清液补给（可选） | endgame:cycle_purge、endgame:cycle_base | 交付 catalyst_precursor_t7 ×10；交付 catalyst_tank ×1 | 经验 30 |
