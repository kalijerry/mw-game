# 工厂：发电（light:fac_power）

共 66 个任务。本文件由任务数据生成，不要手改。

| 任务 | 标题 | 前置 | 完成条件 | 奖励 |
| --- | --- | --- | --- | --- |
| light:pow_fuel_stock | 燃料储备 |  | 持有 煤块 或 木炭 ×64 | wire ×4 |
| light:pow_brick_boiler | 砖砌锅炉（可选） | light:pow_steam_safe | 放置 boiler_brick_controller_t2 ×1；放置 boiler_firebox_t2 ×3；放置 boiler_water_tank_t2 ×3；放置 shell_t1 或 shell_t2 或 shell_t3 或 shell_t4 或 shell_t5 或 shell_t6 或 shell_t7 或 shell_window ×8；放置 port_item_in ×1；放置 port_fluid_in_t1 或 port_fluid_in_t2 或 port_fluid_in_t3 或 port_fluid_in_t4 或 port_fluid_in_t5 或 port_fluid_in_t6 或 port_fluid_in_t7 ×1；放置 port_fluid_out_t1 或 port_fluid_out_t2 或 port_fluid_out_t3 或 port_fluid_out_t4 或 port_fluid_out_t5 或 port_fluid_out_t6 或 port_fluid_out_t7 ×1 | iron_plate ×8 |
| light:pow_dry_store | 干式贮存场（可选） | light:pow_basin_out | 放置 dry_store_controller_t6 ×1；放置 spent_rod_cask ×48；放置 shell_t1 或 shell_t2 或 shell_t3 或 shell_t4 或 shell_t5 或 shell_t6 或 shell_t7 或 shell_window ×82；放置 cask_crane_t6 ×1；放置 port_energy_t1 或 port_energy_t2 或 port_energy_t3 或 port_energy_t4 或 port_energy_t5 或 port_energy_t6 或 port_energy_t7 ×1；放置 port_item_in ×1；放置 port_item_out ×1 | ingot_titanium ×32；经验 150 |
| light:pow_bank | 发电机组 | light:pow_fuel_stock | 放置 generator ×3；放置 cable ×8 | circuit ×4 |
| light:pow_wind | 风轮排 | light:pow_fuel_stock | 放置 wind_hub ×3 | 铜锭 ×4 |
| light:pow_water | 水轮组 | light:pow_fuel_stock | 放置 waterwheel_t1 ×2 | iron_plate ×4 |
| light:pow_boiler | 蒸汽机组 | light:pow_fuel_stock | 放置 boiler_small_t0 ×1；放置 steam_engine_t0 ×1；放置 传动轴 ×2 | 齿轮 ×4 |
| light:pow_supply_coal | 供应煤块 | light:pow_fuel_stock | 交付 煤块 ×64 | 铜锭 ×16 |
| light:pow_incinerator_big | 大型焚烧炉（可选） | light:pow_boiler | 放置 incinerator_large_controller_t3 ×1；放置 incinerator_large_liner_t3 ×26；放置 port_item_in ×1；放置 port_energy_t1 或 port_energy_t2 或 port_energy_t3 或 port_energy_t4 或 port_energy_t5 或 port_energy_t6 或 port_energy_t7 ×1 | circuit ×4 |
| light:pow_dry_out | 陈化的燃料棒（可选） | light:pow_dry_store | 持有 fission_rod_aged ×8 | rod_uranium ×8 |
| light:pow_cable1 | 一级电缆 | light:pow_bank | 持有 cable_t1 ×16 | 齿轮 ×4 |
| light:pow_cutter | 线缆钳 | light:pow_bank | 持有 cable_cutter ×1 | 铁锭 ×4 |
| light:pow_support | 支架和接线盒 | light:pow_bank | 持有 cable_support ×8；持有 cable_junction ×4 | 齿轮 ×4 |
| light:pow_battery | 储能柜 | light:pow_bank | 持有 battery ×2 | ingot_aluminum ×4 |
| light:pow_geo | 地热井 T1（可选） | light:pow_water | 持有 geothermal_well_t1 ×1 | 齿轮 ×4 |
| light:pow_gas | 燃气发电机 T1（可选） | light:pow_bank | 持有 gas_generator_t1 ×1 | plate_aluminum ×4 |
| light:pow_decay | 衰变热电池 T1（可选） | light:pow_bank | 持有 decay_generator_t1 ×1 | plate_titanium ×4 |
| light:pow_incinerator | 焚烧炉 T1（可选） | light:pow_bank | 持有 incinerator_t1 ×1 | iron_plate ×4 |
| light:pow_cell_charge | 充电站 | light:pow_bank | 放置 charge_pad_t1 ×1；放置 cable ×4 | plate_aluminum ×4 |
| light:pow_engine_up | 大型蒸汽机 T2（可选） | light:pow_boiler | 持有 steam_engine_t2 ×1 | circuit ×4 |
| light:pow_steam_safe | 汽包和泄压阀（可选） | light:pow_boiler | 持有 steam_tank_t0 ×1；持有 steam_relief_valve_t0 ×1 | iron_plate ×4 |
| light:pow_solar_boiler | 太阳能锅炉（可选） | light:pow_boiler | 放置 solar_boiler_t0 ×1；放置 solar_mount ×4 | 齿轮 ×4 |
| light:pow_solar_still | 日照蒸馏器 T0（可选） | light:pow_boiler | 持有 solar_still_t0 ×1 | iron_plate ×4 |
| light:pow_auto_fuel | 自动添燃料 | light:pow_bank | 放置 储物箱 ×1；放置 漏斗 ×1；放置 generator ×1 | 铁锭 ×5 |
| light:pow_auto_steam | 自动给水锅炉（可选） | light:pow_boiler | 放置 water_pump_t0 ×1；放置 boiler_small_t0 ×1；放置 steam_engine_t0 ×1 | iron_plate ×4 |
| light:pow_grand_turbine | 整机汽轮机组（可选） | light:pow_turbine_build | 放置 grand_turbine_controller_t6 ×1；放置 turbine_hp_casing_t6 ×1；放置 turbine_lp_casing_t6 ×3；放置 turbine_generator_t6 ×1；放置 turbine_exciter_t6 ×1；放置 shell_t1 或 shell_t2 或 shell_t3 或 shell_t4 或 shell_t5 或 shell_t6 或 shell_t7 或 shell_window ×1240；放置 turbine_steam_inlet_t3 ×1；放置 turbine_condensate_outlet_t3 ×1；放置 port_energy_t1 或 port_energy_t2 或 port_energy_t3 或 port_energy_t4 或 port_energy_t5 或 port_energy_t6 或 port_energy_t7 ×1 | ingot_tungsten ×64；经验 300 |
| light:pow_array | 储能阵列（可选） | light:pow_battery_up | 放置 storage_array_controller ×1；放置 array_cell_t3 或 array_cell_t4 或 array_cell_t5 或 array_cell_t6 或 array_cell_t7 ×1；放置 structure_shell_t0 或 structure_shell_t1 或 structure_shell_t2 或 structure_shell_t3 或 structure_shell_t4 或 structure_shell_t5 或 structure_shell_t6 或 structure_shell_t7 ×8；放置 energy_port_t1_w1 或 energy_port_t1_w2 或 energy_port_t1_w4 或 energy_port_t2_w1 或 energy_port_t2_w2 或 energy_port_t2_w4 或 energy_port_t3_w1 或 energy_port_t3_w2 或 energy_port_t3_w4 或 energy_port_t4_w1 或 energy_port_t4_w2 或 energy_port_t4_w4 或 energy_port_t5_w1 或 energy_port_t5_w2 或 energy_port_t5_w4 或 energy_port_t6_w1 或 energy_port_t6_w2 或 energy_port_t6_w4 或 energy_port_t7_w1 或 energy_port_t7_w2 或 energy_port_t7_w4 ×1 | circuit ×4 |
| light:pow_cable2 | 二级电缆（可选） | light:pow_cable1 | 持有 cable_t2 ×16 | circuit ×4 |
| light:pow_transformer | 1→0 变压器 T1 | light:pow_cable1 | 持有 transformer_t1 ×1 | circuit ×4 |
| light:pow_grid_switch | 线路开关 | light:pow_cable1 | 持有 grid_switch ×1 | plate_aluminum ×4 |
| light:pow_buffered | 带储能的干线 | light:pow_battery、light:pow_cable1 | 放置 battery ×2；放置 cable_t1 ×8 | plate_steel ×4 |
| light:pow_solar | 一级光伏板 | light:pow_battery | 持有 solar_panel_t1 ×8 | ingot_aluminum ×4 |
| light:pow_semifluid | 半流体发电机 T1（可选） | light:pow_gas | 持有 semifluid_generator_t1 ×1 | gear_aluminum ×4 |
| light:pow_cells_full | 一级电池 T1 | light:pow_cell_charge | 持有 cell_t1 ×4 | circuit ×4 |
| light:pow_fuelcell | 燃料电池（可选） | light:pow_battery、light:pow_gas | 持有 fuel_cell_controller_t3 ×1；持有 fuel_cell_stack_t3 ×2 | circuit ×4 |
| light:pow_supply_cable | 供应电缆 | light:pow_cable1 | 交付 cable_t1 ×16 | 铁锭 ×32 |
| light:pow_net_fuel | 库网供燃料 | light:pow_auto_fuel | 放置 vault_port_out ×1；放置 漏斗 ×1；放置 generator ×1 | wire ×4 |
| light:pow_charge_auto | 电池自动轮换（可选） | light:pow_cell_charge | 放置 charge_pad_t1 ×1；放置 vault_port_out ×1；放置 vault_port_in ×1 | plate_aluminum ×4 |
| light:pow_enriched | 富集燃料堆（可选） | light:pow_core_parts | 放置 enriched_reactor_controller_t4 ×1；放置 enriched_reactor_casing_t4 ×25；放置 port_fluid_in_t1 ×1；放置 reactor_coolant_port_t4 ×1；放置 reactor_waste_port_t4 ×1；放置 port_energy_t1 或 port_energy_t2 或 port_energy_t3 或 port_energy_t4 或 port_energy_t5 或 port_energy_t6 或 port_energy_t7 ×1 | rod_uranium ×4 |
| light:pow_tower | 储能塔（可选） | light:pow_array | 放置 vault_core ×1；放置 vault_shell ×4；放置 vault_layer_t1 ×1；放置 vault_port_t3 或 vault_port_t4 或 vault_port_t5 或 vault_port_t6 或 vault_port_t7 ×1 | circuit ×4 |
| light:pow_cable_top | 高档电缆（可选） | light:pow_cable2 | 放置 cable_t3 或 cable_t4 或 cable_t5 或 cable_t6 或 cable_t7 ×8 | iron_plate ×4 |
| light:pow_transformer_top | 高档变压器（可选） | light:pow_transformer、light:pow_cable2 | 持有 transformer_t2 或 transformer_t3 或 transformer_t4 或 transformer_t5 ×1 | 齿轮 ×4 |
| light:pow_diode | 单向阀 | light:pow_grid_switch | 持有 grid_diode ×1 | gear_aluminum ×4 |
| light:pow_meter | 电表和标牌（可选） | light:pow_grid_switch | 持有 grid_meter ×1；持有 grid_label ×1 | plate_aluminum ×4 |
| light:pow_battery_up | 大容量储能（可选） | light:pow_buffered | 持有 battery_t2 或 battery_t3 ×1 | circuit ×4 |
| light:pow_cell_up | 高级充电垫 T3（可选） | light:pow_cells_full | 持有 charge_pad_t3 ×1 | circuit ×4 |
| light:pow_priority | 出力优先级调节器（可选） | light:pow_buffered | 持有 charge_priority_controller ×1 | gear_aluminum ×4 |
| light:pow_turbine | 大型汽轮机控制器 T3（可选） | light:pow_boiler、light:pow_cable2 | 持有 turbine_controller_t3 ×1 | circuit ×4 |
| light:pow_pumped | 抽水蓄能 | light:pow_buffered | 持有 pumped_station_controller_t2 ×1；持有 pump_unit_t2 ×1；持有 turbine_unit_t2 ×1 | circuit ×4 |
| light:pow_unattended | 免燃料电网 | light:pow_buffered、light:pow_wind、light:pow_solar | 放置 wind_hub ×2；放置 solar_panel_t1 ×4；放置 battery ×2 | 铜锭 ×4 |
| light:pow_pool | 池式大堆芯（可选） | light:pow_core_parts | 放置 pool_core_controller_t6 ×1；放置 pool_core_grid_t6 ×192；放置 shell_t1 或 shell_t2 或 shell_t3 或 shell_t4 或 shell_t5 或 shell_t6 或 shell_t7 或 shell_window 或 fission_core_casing_t3 ×1029；放置 pool_rod_drive_t6 ×1；放置 pool_refueler_t6 ×1；放置 fission_steam_port_t3 ×1；放置 port_fluid_in_t1 或 port_fluid_in_t2 或 port_fluid_in_t3 或 port_fluid_in_t4 或 port_fluid_in_t5 或 port_fluid_in_t6 或 port_fluid_in_t7 ×1；放置 port_item_in ×1；放置 port_item_out ×1 | ingot_tungsten ×64；经验 300 |
| light:pow_fusion | 聚变环（可选） | light:pow_core_parts | 放置 fusion_ring_controller_t5 或 fusion_ring_controller_t6 或 fusion_ring_controller_t7 ×1；放置 fusion_ring_segment_t5 或 fusion_ring_segment_t6 或 fusion_ring_segment_t7 ×15；放置 fusion_magnet_t5 或 fusion_magnet_t6 或 fusion_magnet_t7 ×4；放置 fusion_fuel_port_t5 ×2；放置 fusion_plasma_port_t5 ×1；放置 port_energy_t1 或 port_energy_t2 或 port_energy_t3 或 port_energy_t4 或 port_energy_t5 或 port_energy_t6 或 port_energy_t7 ×1；放置 shell_t1 或 shell_t2 或 shell_t3 或 shell_t4 或 shell_t5 或 shell_t6 或 shell_t7 或 shell_window ×48 | ingot_tungsten ×16 |
| light:pow_busbar | 母线（可选） | light:pow_transformer_top、light:pow_cable_top | 持有 busbar_t4 ×8；持有 busbar_terminal_t1 ×2 | iron_plate ×4 |
| light:pow_recorder | 停电记录（可选） | light:pow_meter | 持有 outage_recorder ×1；持有 warning_sign ×1 | gear_aluminum ×4 |
| light:pow_solar_up | 高档光伏（可选） | light:pow_solar、light:pow_battery_up | 持有 solar_panel_t2 或 solar_panel_t3 或 solar_panel_t4 或 solar_panel_t5 ×1 | circuit ×4 |
| light:pow_turbine_build | 摆出汽轮机（可选） | light:pow_turbine | 放置 turbine_controller_t3 ×1；放置 turbine_steam_inlet_t3 ×1；放置 turbine_condensate_outlet_t3 ×1；放置 steam_valve_t3 ×1 | iron_rod ×4 |
| light:pow_core_pumps | 核心用大型水泵机组 | light:pow_pumped | 持有 pump_unit_large_t4 ×2 | circuit ×4 |
| light:pow_shed | 库网专线 | light:pow_unattended、light:pow_grid_switch | 放置 grid_switch ×1；放置 grid_diode ×1；放置 battery ×1 | 铜锭 ×4 |
| light:pow_basin | 乏燃料水池（可选） | light:pow_fission | 放置 fuel_basin_controller_t6 ×1；放置 pool_core_grid_t6 ×64；放置 shell_t1 或 shell_t2 或 shell_t3 或 shell_t4 或 shell_t5 或 shell_t6 或 shell_t7 或 shell_window 或 fission_core_casing_t3 ×533；放置 basin_cooling_pump_t6 ×1；放置 basin_hoist_t6 ×1；放置 port_fluid_in_t1 或 port_fluid_in_t2 或 port_fluid_in_t3 或 port_fluid_in_t4 或 port_fluid_in_t5 或 port_fluid_in_t6 或 port_fluid_in_t7 ×1；放置 port_item_in ×1；放置 port_item_out ×1 | ingot_titanium ×32；经验 150 |
| light:pow_plasma | 等离子涡轮（可选） | light:pow_fusion | 放置 plasma_turbine_controller_t5 ×1；放置 shell_t1 或 shell_t2 或 shell_t3 或 shell_t4 或 shell_t5 或 shell_t6 或 shell_t7 或 shell_window 或 plasma_turbine_casing_t5 ×22；放置 port_fluid_in_t1 ×1；放置 fusion_plasma_port_t5 ×1；放置 port_energy_t1 或 port_energy_t2 或 port_energy_t3 或 port_energy_t4 或 port_energy_t5 或 port_energy_t6 或 port_energy_t7 ×1 | ingot_titanium ×16 |
| light:pow_rotor | 汽轮机叶轮（可选） | light:pow_turbine_build | 持有 turbine_rotor_iron 或 turbine_rotor_steel ×1 | plate_steel ×4 |
| light:pow_fission | 裂变堆芯控制器 T3（可选） | light:pow_turbine_build、light:pow_grid_switch | 持有 fission_core_controller_t3 ×1 | 齿轮 ×4 |
| light:pow_basin_out | 冷却好的燃料棒（可选） | light:pow_basin | 持有 fission_rod_cooled ×8 | rod_uranium ×8 |
| light:pow_cooling | 冷却塔块（可选） | light:pow_fission | 持有 cooling_tower ×1 | rod_uranium ×4 |
| light:pow_core_parts | 堆芯部件（可选） | light:pow_fission | 持有 fission_fuel_rod ×4；持有 fission_moderator ×4；持有 fission_heat_sink ×4 | rod_uranium ×4 |
| light:pow_first_fuel | 首批燃料棒（可选） | light:pow_core_parts、light:pow_cooling | 持有 fission_rod_fresh ×4 | rod_uranium ×4 |
