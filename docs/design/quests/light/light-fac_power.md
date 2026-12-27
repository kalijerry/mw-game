# 工厂：发电（light:fac_power）

共 61 个任务。本文件由任务数据生成，不要手改。

| 任务 | 标题 | 前置 | 完成条件 | 奖励 |
| --- | --- | --- | --- | --- |
| light:pow_generator | 发电机 |  | 持有 generator ×1 | 经验 5 |
| light:pow_charcoal | 燃料储备 | light:pow_generator | 持有 煤块 或 木炭 ×32 | 经验 8 |
| light:pow_cable | 电缆 | light:pow_generator | 持有 cable ×32 | 经验 8 |
| light:pow_wind | 风机机舱 | light:pow_generator | 持有 wind_hub ×1 | 经验 8 |
| light:pow_solar | 一级光伏板 | light:pow_generator | 持有 solar_panel_t1 ×4 | 经验 8 |
| light:pow_cable1 | 一级电缆 | light:pow_cable | 持有 cable_t1 ×16 | 经验 11 |
| light:pow_cutter | 线缆钳 | light:pow_cable | 持有 cable_cutter ×1 | 经验 11 |
| light:pow_support | 支架和接线盒 | light:pow_cable | 持有 cable_support ×8；持有 cable_junction ×4 | 经验 11 |
| light:pow_battery_pack | 一级电池组 T1 | light:pow_cable | 持有 battery_pack_t1 ×2 | 经验 11 |
| light:pow_water | 金属水轮 T1 | light:pow_wind | 持有 waterwheel_t1 ×1 | 经验 11 |
| light:pow_solar2 | 二级光伏板 T2（可选） | light:pow_solar | 持有 solar_panel_t2 ×1 | 经验 11 |
| light:pow_gen2 | 二级燃烧发电机 T2（可选） | light:pow_charcoal | 持有 generator_t2 ×1 | 经验 11 |
| light:pow_boiler | 小锅炉 T0 | light:pow_charcoal | 持有 boiler_small_t0 ×1 | 经验 11 |
| light:pow_cable2 | 二级电缆（可选） | light:pow_cable1 | 持有 cable_t2 ×16 | 经验 14 |
| light:pow_grid_switch | 线路开关 | light:pow_support | 持有 grid_switch ×1 | 经验 14 |
| light:pow_battery | 储能柜 | light:pow_battery_pack | 持有 battery ×1 | 经验 14 |
| light:pow_solar3 | 三级光伏板 T3（可选） | light:pow_solar2 | 持有 solar_panel_t3 ×1 | 经验 14 |
| light:pow_geo | 地热井 T1（可选） | light:pow_water | 持有 geothermal_well_t1 ×1 | 经验 14 |
| light:pow_gas | 燃气发电机 T1（可选） | light:pow_gen2 | 持有 gas_generator_t1 ×1 | 经验 14 |
| light:pow_decay | 衰变热电池 T1（可选） | light:pow_gen2 | 持有 decay_generator_t1 ×1 | 经验 14 |
| light:pow_incinerator | 焚烧炉 T1（可选） | light:pow_gen2 | 持有 incinerator_t1 ×1 | 经验 14 |
| light:pow_engine | 蒸汽机组 | light:pow_boiler | 放置 boiler_small_t0 ×1；放置 steam_engine_t0 ×1 | 经验 14 |
| light:pow_solar_still | 日照蒸馏器 T0（可选） | light:pow_boiler | 持有 solar_still_t0 ×1 | 经验 14 |
| light:pow_transformer | 1→0 变压器 T1 | light:pow_cable1 | 持有 transformer_t1 ×1 | 经验 14 |
| light:pow_cable3 | 三级电缆（可选） | light:pow_cable2 | 持有 cable_t3 ×16 | 经验 17 |
| light:pow_diode | 单向阀 | light:pow_grid_switch | 持有 grid_diode ×1 | 经验 17 |
| light:pow_meter | 电网计量表（可选） | light:pow_grid_switch | 持有 grid_meter ×1 | 经验 17 |
| light:pow_battery2 | 二级储能柜 T2（可选） | light:pow_battery | 持有 battery_t2 ×1 | 经验 17 |
| light:pow_cell | 一级电池（空） T1 | light:pow_battery | 持有 cell_t1_empty ×4 | 经验 17 |
| light:pow_priority | 出力优先级调节器（可选） | light:pow_battery | 持有 charge_priority_controller ×1 | 经验 17 |
| light:pow_solar4 | 四级光伏板 T4（可选） | light:pow_solar3 | 持有 solar_panel_t4 ×1 | 经验 17 |
| light:pow_semifluid | 半流体发电机 T1（可选） | light:pow_gas | 持有 semifluid_generator_t1 ×1 | 经验 17 |
| light:pow_engine2 | 大型蒸汽机 T2（可选） | light:pow_engine | 持有 steam_engine_t2 ×1 | 经验 17 |
| light:pow_steam_tank | 汽包和泄压阀（可选） | light:pow_engine | 持有 steam_tank_t0 ×1；持有 steam_relief_valve_t0 ×1 | 经验 17 |
| light:pow_solar_boiler | 太阳能锅炉（可选） | light:pow_engine | 持有 solar_boiler_t0 ×1；持有 solar_mount ×4 | 经验 17 |
| light:pow_transformer2 | 2→1 变压器 T2（可选） | light:pow_transformer | 持有 transformer_t2 ×1 | 经验 17 |
| light:pow_turbine | 大型汽轮机控制器 T3（可选） | light:pow_engine | 持有 turbine_controller_t3 ×1 | 经验 17 |
| light:pow_fuelcell | 燃料电池（可选） | light:pow_battery | 持有 fuel_cell_controller_t3 ×1；持有 fuel_cell_stack_t3 ×1 | 经验 17 |
| light:pow_pumped | 抽水蓄能（可选） | light:pow_battery | 持有 pumped_station_controller_t2 ×1；持有 pump_unit_t2 ×1；持有 turbine_unit_t2 ×1 | 经验 17 |
| light:pow_cable4 | 四级电缆（可选） | light:pow_cable3 | 持有 cable_t4 ×16 | 经验 20 |
| light:pow_label | 标牌（可选） | light:pow_meter | 持有 grid_label ×1；持有 warning_sign ×1 | 经验 20 |
| light:pow_recorder | 断电记录仪（可选） | light:pow_meter | 持有 outage_recorder ×1 | 经验 20 |
| light:pow_battery3 | 三级储能柜 T3（可选） | light:pow_battery2 | 持有 battery_t3 ×1 | 经验 20 |
| light:pow_charge_pad | 充电垫 T1 | light:pow_cell | 持有 charge_pad_t1 ×1 | 经验 20 |
| light:pow_solar5 | 五级光伏板 T5（可选） | light:pow_solar4 | 持有 solar_panel_t5 ×1 | 经验 20 |
| light:pow_transformer3 | 3→2 变压器 T3（可选） | light:pow_transformer2 | 持有 transformer_t3 ×1 | 经验 20 |
| light:pow_turbine_io | 汽轮机配件（可选） | light:pow_turbine | 持有 turbine_steam_inlet_t3 ×1；持有 turbine_condensate_outlet_t3 ×1；持有 steam_valve_t3 ×1 | 经验 20 |
| light:pow_rotor | 叶轮（可选） | light:pow_turbine | 持有 turbine_rotor_iron 或 turbine_rotor_steel ×1 | 经验 20 |
| light:pow_cable5 | 五级电缆（可选） | light:pow_cable4 | 持有 cable_t5 ×16 | 经验 23 |
| light:pow_cell_full | 一级电池 T1 | light:pow_charge_pad | 持有 cell_t1 ×4 | 经验 23 |
| light:pow_transformer4 | 4→3 变压器 T4（可选） | light:pow_transformer3 | 持有 transformer_t4 ×1 | 经验 23 |
| light:pow_fission | 裂变堆芯控制器 T3（可选） | light:pow_turbine_io | 持有 fission_core_controller_t3 ×1 | 经验 23 |
| light:pow_cable6 | 六级电缆（可选） | light:pow_cable5 | 持有 cable_t6 ×8 | 经验 26 |
| light:pow_charge_pad3 | 高级充电垫 T3（可选） | light:pow_cell_full | 持有 charge_pad_t3 ×1 | 经验 26 |
| light:pow_transformer5 | 5→4 变压器 T5（可选） | light:pow_transformer4 | 持有 transformer_t5 ×1 | 经验 26 |
| light:pow_busbar | 母线（可选） | light:pow_transformer4 | 持有 busbar_t4 ×8；持有 busbar_terminal_t1 ×2 | 经验 26 |
| light:pow_fission_parts | 堆芯部件（可选） | light:pow_fission | 持有 fission_fuel_rod ×4；持有 fission_moderator ×4；持有 fission_heat_sink ×4 | 经验 26 |
| light:pow_fuel | 新燃料棒（可选） | light:pow_fission | 持有 fission_rod_fresh ×2 | 经验 26 |
| light:pow_cooling | 冷却塔块（可选） | light:pow_fission | 持有 cooling_tower ×1 | 经验 26 |
| light:pow_cable7 | 七级电缆（可选） | light:pow_cable6 | 持有 cable_t7 ×8 | 经验 29 |
| light:pow_cell3 | 二三档电池（可选） | light:pow_charge_pad3 | 持有 cell_t2 ×2；持有 cell_t3 ×2 | 经验 29 |
