# 难熔件（machine:smart_refractory）

共 18 个任务。本文件由任务数据生成，不要手改。

| 任务 | 标题 | 前置 | 完成条件 | 奖励 |
| --- | --- | --- | --- | --- |
| machine:w_forge | 高温锻打 | machine:w_bar | 持有 w_forged ×8 | plate_steel ×2 |
| machine:casing_blank | 机壳坯 | machine:w_annealed | 持有 casing_blank_t6 ×4 | plate_steel ×2 |
| machine:w_anneal_line | 退火间 | machine:w_forge | 放置 annealing_furnace ×2 | brick ×8 |
| machine:steady_room | 恒温间 | machine:casing_blank | 放置 component_line_controller_t6 ×1；持有 brick ×32 | brick ×8 |
| machine:bond_coat | 粘结层合金粉 | machine:casing_blank | 持有 bond_coat_powder ×8 | nickel_master_alloy ×1 |
| machine:w_annealed | 退火钨锭 | machine:w_anneal_line | 交付 ingot_tungsten ×16 | 经验 30 |
| machine:w_scrap | 开裂回粉（可选） | machine:w_forge | 持有 powder_tungsten ×8 | 经验 30 |
| machine:fit_casing | 选配机壳 | machine:steady_room | 交付 casing_t6 ×4 | 经验 60 |
| machine:strip_off | 超差件返修（可选） | machine:fit_casing | 持有 casing_off_t6 ×1 | 经验 30 |
| machine:thin_coat | 薄涂层 | machine:bond_coat | 持有 turbine_blade ×8 | alumina ×8 |
| machine:single_crystal | 拉单晶 | machine:bond_coat | 交付 sx_cast ×2 | 经验 60 |
| machine:die_blank | 压模坯 | machine:w_annealed | 持有 die_forged ×1 | plate_steel ×2 |
| machine:fit_drive | 选配驱动件 | machine:fit_casing | 持有 drive_t6 ×4 | tube_tungsten ×2 |
| machine:fit_actuator | 选配执行件 | machine:fit_casing | 持有 actuator_t6 ×4 | rod_tungsten ×4 |
| machine:sx_solution | 去壳固溶 | machine:single_crystal | 持有 sx_blank ×4 | ceramic_shell ×2 |
| machine:die_ready | 钨压模 | machine:die_blank | 交付 die_tungsten ×1 | brick ×4 |
| machine:sx_blade | 单晶叶片 | machine:sx_solution | 持有 turbine_blade_sx ×4 | bond_coat_powder ×4 |
| machine:die_rods | 压模挤杆 | machine:die_ready | 持有 rod_tungsten ×60 | 经验 60 |
