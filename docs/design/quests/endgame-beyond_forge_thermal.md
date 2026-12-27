# 熔星炉温区与余热（endgame:beyond_forge_thermal）

共 31 个任务。本文件由任务数据生成，不要手改。

| 任务 | 标题 | 前置 | 完成条件 | 奖励 |
| --- | --- | --- | --- | --- |
| endgame:cycle_ignitor | 点火器 | endgame:forge_shell | 放置 star_forge_ignitor ×1 | powder_coal ×2 |
| endgame:cycle_wire | 绕线分流 | endgame:stellar | 持有 stellar_alloy_rod ×4；持有 stellar_alloy_wire ×4 | 石英 ×2 |
| endgame:cycle_core | 核心定位 | endgame:cycle_ignitor | 放置 star_forge_core ×1 | powder_coal ×2 |
| endgame:cycle_energy | 高压引出 | endgame:cycle_wire、endgame:casing_t7 | 放置 star_forge_energy_port_t7 ×1 | 经验 30 |
| endgame:cycle_port | 燃料口 | endgame:cycle_core、endgame:fuel | 放置 star_forge_fuel_port ×1 | powder_coal ×2 |
| endgame:cycle_burn | 低温持火 | endgame:cycle_core、endgame:smelt_bay | 放置 star_forge_burn_console ×1 | powder_coal ×2 |
| endgame:cycle_depot | 整仓点火 | endgame:cycle_port | 持有 star_fuel_depot ×4 | 石英 ×2 |
| endgame:cycle_out | 热锭出口 | endgame:cycle_burn、endgame:forge_ports | 放置 star_forge_hot_out ×1 | powder_coal ×2 |
| endgame:cycle_melt | 中温出液 | endgame:molten_bay、endgame:cycle_port | 放置 star_forge_molten_out ×1 | 石英 ×2 |
| endgame:cycle_ion | 高温电离 | endgame:plasma_bay、endgame:cycle_port | 放置 star_forge_plasma_out ×1 | 经验 30 |
| endgame:cycle_trim | 散料补仓（可选） | endgame:cycle_depot | 交付 star_fuel_depot ×3；交付 star_core_fuel ×50 | 经验 30 |
| endgame:cycle_ash_mix | 炉灰配陶 | endgame:cycle_out、endgame:ash | 持有 star_ceramic_dust ×4 | 石英 ×2 |
| endgame:cycle_mill | 星熔粉末 | endgame:stellar、endgame:cycle_out | 持有 stellar_alloy_dust ×1；持有 stellar_alloy_tiny_dust ×9 | 石英 ×2 |
| endgame:cycle_fire | 烧结耐材 | endgame:cycle_ash_mix | 持有 star_ceramic_ingot ×4 | brick ×2 |
| endgame:cycle_sheet | 星熔淬板 | endgame:cycle_mill、endgame:cycle_ash_mix | 持有 stellar_alloy_plate ×4 | brick ×2 |
| endgame:cycle_tank | 冷热分罐 | endgame:cycle_fire、endgame:cycle_ion | 放置 plasma_tank ×2 | 石英 ×2 |
| endgame:cycle_tube | 冷凝盘管 | endgame:cycle_sheet | 持有 stellar_alloy_tube ×2 | brick ×2 |
| endgame:cycle_gear | 余热传动 | endgame:cycle_sheet、endgame:cycle_wire | 持有 stellar_alloy_gear ×2 | brick ×2 |
| endgame:cycle_inner | 内环骨架 | endgame:cycle_wire、endgame:cycle_fire | 持有 star_forge_ring_t1 ×1 | 石英 ×2 |
| endgame:cycle_tile | 耐材分区（可选） | endgame:cycle_fire | 放置 deco_star_ceramic_cracked ×8；放置 deco_star_ceramic_chiseled ×4 | 经验 30 |
| endgame:cycle_cold | 冷凝储运 | endgame:cycle_tube、endgame:cycle_tank | 放置 plasma_condenser ×1；机器产出 cooled_plasma 1000 毫升 | brick ×2 |
| endgame:cycle_heat | 工质余热 | endgame:cycle_gear | 放置 hot_medium_generator ×1 | 经验 30 |
| endgame:cycle_drive | 齿轮中环 | endgame:cycle_gear、endgame:cycle_inner | 持有 star_forge_ring_t2 ×1；持有 stellar_alloy_gear ×2 | brick ×2 |
| endgame:cycle_facade | 引流与导热 | endgame:cycle_sheet、endgame:cycle_tube、endgame:cycle_wire | 持有 deco_star_forge_graviton_panel ×8；持有 deco_star_forge_phonon_conduit ×8 | 石英 ×2 |
| endgame:cycle_garden | 回收旧砖（可选） | endgame:cycle_tile | 放置 deco_star_ceramic_overgrown ×8 | 经验 30 |
| endgame:cycle_hot | 用前汽化 | endgame:cycle_cold、endgame:cycle_wire | 放置 plasma_vaporizer ×1；机器产出 hot_plasma 1000 毫升 | brick ×2 |
| endgame:cycle_outer | 稳定外环 | endgame:cycle_drive、endgame:cycle_kit | 持有 star_forge_ring_t3 ×1 | 经验 30 |
| endgame:cycle_console | 恒星外观台（可选） | endgame:cycle_facade、endgame:cycle_preview | 放置 star_forge_cosmetic_console ×1 | 经验 30 |
| endgame:cycle_turbine | 送入涡轮 | endgame:cycle_hot | 放置 plasma_turbine_controller_t5 ×1；持有 plasma_tank ×1 | 经验 30 |
| endgame:cycle_bay | 快速再生舱 | endgame:cycle_outer | 放置 star_forge_final_bay ×1；机器产出 catalyst_fluid_t7 900 毫升 | 经验 30 |
| endgame:cycle_service | 双路检修（可选） | endgame:cycle_bay、endgame:cycle_turbine、endgame:cycle_heat | 交付 plasma_tank ×1；交付 catalyst_drain_valve ×1；交付 star_fuel_depot ×4 | 经验 30 |
