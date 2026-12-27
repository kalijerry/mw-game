# 工厂：加工（light:fac_factory）

共 102 个任务。本文件由任务数据生成，不要手改。

| 任务 | 标题 | 前置 | 完成条件 | 奖励 |
| --- | --- | --- | --- | --- |
| light:fac_line | 粉碎熔炼线 |  | 放置 crusher ×1；放置 熔炉 ×1；放置 漏斗 ×2 | 铁锭 ×6 |
| light:fac_smelter | 多方块冶炼炉（可选） | light:fac_furnace3 | structure:formed/smelter ×1 | iron_plate ×8 |
| light:gap_quicklime | 石灰窑（可选） | light:fac_kiln | 放置 石灰窑 ×1；机器产出 生石灰 ×12 | 石灰岩 ×16 |
| light:gap_gearbox | 齿轮箱（可选） | light:fac_gear_stock | 放置 齿轮箱 ×1 | 齿轮 ×4 |
| light:fac_line_stock | 成批铁锭铜锭 | light:fac_line | 持有 铁锭 ×64；持有 铜锭 ×64 | 齿轮 ×4 |
| light:fac_furnace_bank | 熔炉排 | light:fac_line | 放置 熔炉 ×6 | 经验 8 |
| light:fac_sand | 玻璃 | light:fac_line | 持有 玻璃 ×32 | 经验 8 |
| light:fac_drill_rig | 拼出批量钻机（可选） | light:fac_bulk_drill | 放置 bulk_drill_t1 或 bulk_drill_t2 或 bulk_drill_t3 ×1；放置 drill_power ×1；放置 drill_shaker ×1；放置 plant_control ×1；放置 plant_power ×1 | 齿轮 ×8 |
| light:gap_mortar | 灰浆砖墙与石灰地砖（可选） | light:gap_quicklime | 放置 灰浆砖墙 ×32；放置 石灰地砖 ×32 | 细沙 ×32 |
| light:fac_crusher2 | 粉碎机 T2 | light:fac_line_stock | 持有 crusher_t2 ×1 | 经验 11 |
| light:fac_furnace2 | 熔炉 T2 | light:fac_line_stock | 持有 furnace_t2 ×1 | 经验 11 |
| light:fac_press | 两台冲压机 | light:fac_line_stock | 放置 press ×2 | iron_plate ×4 |
| light:fac_anvil | 锻砧（可选） | light:fac_line_stock | 持有 锻砧 ×1 | 铁锭 ×7 |
| light:fac_sawmill | 锯木台（可选） | light:fac_line_stock | 放置 sawmill_t1 ×1 | iron_plate ×4 |
| light:fac_kiln | 土窑（可选） | light:fac_line_stock | 放置 土窑 ×1 | 经验 11 |
| light:fac_grain | 磨坊（可选） | light:fac_line_stock | 持有 磨坊 ×1 | 经验 11 |
| light:fac_drying | 晾晒架（可选） | light:fac_line_stock | 持有 drying_rack ×1 | 经验 11 |
| light:fac_magazine | 车床配刀库（可选） | light:fac_lathe_up | 放置 lathe_t5 ×1；放置 tool_magazine ×1；放置 plant_control ×1；放置 plant_power ×1 | plate_aluminum ×4 |
| light:gap_glaze | 釉面砖墙（可选） | light:gap_quicklime、light:fac_bricks | 机器产出 釉面砖 ×32；放置 釉面砖墙 ×32 | brick ×16 |
| light:gap_builder | 施工机器人出厂（可选） | light:plant_robot_out | plant:output/robot/robot_builder ×1 | iron_plate ×16 |
| light:fac_t2_ingots | 铅锭和银锭 | light:fac_furnace2 | 持有 ingot_lead ×16；持有 ingot_silver ×8 | plate_lead ×4 |
| light:fac_chromium | 铬锭（可选） | light:fac_furnace2 | 持有 ingot_chromium ×8 | powder_chromium ×4 |
| light:fac_uranium | 铀锭（可选） | light:fac_furnace2 | 持有 ingot_uranium ×8 | powder_uranium ×4 |
| light:fac_plate_stock | 板线备货 | light:fac_press | 机器产出 iron_plate ×64；机器产出 copper_plate ×32；机器产出 wire ×64 | 铁锭 ×7 |
| light:fac_planks | 成批木板（可选） | light:fac_sawmill | 持有 木板 ×192 | 经验 14 |
| light:fac_bricks | 成批砖（可选） | light:fac_kiln | 持有 brick ×64 | 经验 14 |
| light:fac_fed_press | 自动压板位 | light:fac_press | 放置 储物箱 ×1；放置 漏斗 ×1；放置 press ×1 | 齿轮 ×4 |
| light:fac_scrap_line | 废料分选线（可选） | light:fac_recycler | 放置 recycler_t5 ×1；放置 scrap_conveyor ×1；放置 scrap_sorter ×1；放置 plant_control ×1；放置 plant_power ×1 | 齿轮 ×8 |
| light:gap_sieve | 筛分台（可选） | light:fac_line | 放置 筛分台 ×1；机器产出 细沙 ×24 | 经验 10 |
| light:gap_dispatch | 调度控制器（可选） | light:fac_board5、light:fac_tungsten | 放置 dispatch_controller ×1 | circuit ×8 |
| light:fac_furnace3 | 熔炉 T3（可选） | light:fac_t2_ingots | 持有 furnace_t3 ×1 | 经验 17 |
| light:fac_press_up | 压板机 T2 | light:fac_plate_stock | 持有 press_t2 ×1 | 经验 17 |
| light:fac_lathe | 车床 | light:fac_plate_stock | 持有 lathe_t1 ×1 | 铜锭 ×4 |
| light:fac_drawer | 拉丝机 | light:fac_plate_stock | 持有 wire_drawer_t1 ×1 | iron_rod ×4 |
| light:fac_former | 成形机 | light:fac_plate_stock | 持有 former_t1 ×1 | wire ×4 |
| light:fac_core_battery | 核心用电池包 | light:fac_t2_ingots、light:fac_plate_stock | 持有 battery_pack_t1 ×8 | plate_lead ×4 |
| light:fac_supply_plates | 供应铁板 | light:fac_plate_stock | 交付 iron_plate ×64 | 铜锭 ×32 |
| light:gap_mill | 磨盘与磨光石（可选） | light:fac_line | 机器产出 磨光石 ×32 | 经验 10 |
| light:gap_catalyst | 催化熔炉（可选） | light:fac_casing_top | structure:formed/catalyst_forge_small ×1 | 经验 30 |
| light:fac_rod_stock | 杆件备货 | light:fac_lathe | 持有 iron_rod ×32；持有 copper_rod ×16 | 铜锭 ×4 |
| light:fac_fine_wire | 铁线和锡线 | light:fac_drawer | 机器产出 wire_iron ×16；机器产出 wire_tin ×16 | rod_tin ×4 |
| light:fac_gear_stock | 齿轮铁管备货 | light:fac_former | 持有 齿轮 ×32；持有 iron_tube ×16 | 铁锭 ×4 |
| light:fac_parts_line | 零件线 | light:fac_press、light:fac_drawer、light:fac_former | 放置 press ×1；放置 wire_drawer_t1 ×1；放置 former_t1 ×1 | wire ×4 |
| light:fac_server_room | 算力机房（可选） | light:fac_casing2 | 放置 server_room_controller_t2 或 server_room_controller_t3 或 server_room_controller_t4 或 server_room_controller_t5 ×1 | circuit ×4 |
| light:gap_catalyst_alloy | 催化合金锭（可选） | light:gap_catalyst | 持有 catalyst_alloy_ingot ×8 | ingot_titanium ×8 |
| light:fac_lathe_up | 车床升档（可选） | light:fac_rod_stock | 持有 lathe_t2 或 lathe_t3 或 lathe_t4 或 lathe_t5 ×1 | 经验 23 |
| light:fac_drawer_up | 拉丝机升档（可选） | light:fac_fine_wire | 持有 wire_drawer_t2 或 wire_drawer_t3 或 wire_drawer_t4 或 wire_drawer_t5 ×1 | 经验 23 |
| light:fac_former_up | 成形机升档（可选） | light:fac_gear_stock | 持有 former_t2 或 former_t3 或 former_t4 或 former_t5 ×1 | 经验 23 |
| light:fac_circuit | 继电器 | light:fac_parts_line | 持有 circuit ×64 | 齿轮 ×4 |
| light:fac_supply_gears | 供应齿轮 | light:fac_gear_stock | 交付 齿轮 ×32 | iron_tube ×16 |
| light:fac_assembler | 两台装配机 | light:fac_circuit | 放置 assembler ×2 | 齿轮 ×4 |
| light:fac_supply_relay | 供应继电器 | light:fac_circuit | 交付 circuit ×16 | 铜锭 ×32 |
| light:fac_asm2 | 装配机 T2 | light:fac_assembler | 持有 assembler_t2 ×1 | iron_plate ×4 |
| light:fac_casing | 机壳 T1 | light:fac_assembler | 持有 casing_t1 ×8 | rod_bronze ×4 |
| light:fac_casing2 | 机壳 T2 | light:fac_casing | 持有 casing_t2 ×8 | plate_brass ×4 |
| light:fac_alloyer | 合金角 | light:fac_asm2 | 放置 alloyer_t1 ×1；放置 熔炉 ×2 | 铜锭 ×4 |
| light:fac_drive | 驱动件和控制板 | light:fac_casing | 持有 drive_t1 ×8；持有 control_board_t1 ×8 | circuit ×4 |
| light:fac_washer | 洗矿线 | light:fac_casing | 放置 crusher ×1；放置 washer_t1 ×1 | ingot_tin ×4 |
| light:fac_centrifuge | 离心机 | light:fac_casing | 持有 centrifuge_t1 ×1 | circuit ×4 |
| light:fac_fluid_start | 抽水电解（可选） | light:fac_casing | 放置 water_pump_t1 ×1；放置 electrolyzer_t1 ×1 | iron_tube ×4 |
| light:fac_bronze | 青铜和黄铜 | light:fac_alloyer | 持有 ingot_bronze ×16；持有 ingot_brass ×16 | rod_brass ×4 |
| light:fac_steel | 钢锭 | light:fac_alloyer | 持有 ingot_steel ×16 | 铁锭 ×4 |
| light:fac_plastic | 塑料板 | light:fac_alloyer | 持有 plate_plastic ×16 | 经验 30 |
| light:fac_washed | 洗矿副产 | light:fac_washer | 机器产出 powder_tin ×16；机器产出 powder_zinc ×16 | circuit ×4 |
| light:fac_centrifuge2 | 离心机 T2 | light:fac_centrifuge、light:fac_casing2 | 持有 centrifuge_t2 ×1 | ingot_nickel ×8 |
| light:fac_recycler | 回收机 T2 | light:fac_casing2 | 持有 recycler_t2 ×1 | copper_rod ×4 |
| light:fac_mixer | 混合机 T2 | light:fac_casing2 | 持有 mixer_t2 ×1 | circuit ×4 |
| light:fac_cast_line | 铸造线（可选） | light:fac_casing2 | 放置 melter_t2 ×1；放置 caster_t2 ×1 | circuit ×4 |
| light:fac_fluid_cut | 蒸馏与冷却（可选） | light:fac_fluid_start | 放置 still_t1 ×1；放置 cooler_t2 ×1 | iron_tube ×6 |
| light:fac_bulk_furnace | 并行熔炉炉膛段一型（可选） | light:fac_casing2、light:fac_furnace2 | 持有 bulk_furnace_t1 ×1 | 经验 30 |
| light:fac_pump_rig | 抽油机 T1（可选） | light:fac_fluid_start | 持有 pump_rig_t1 ×1 | plate_aluminum ×4 |
| light:fac_air | 空分机 T2（可选） | light:fac_fluid_start | 持有 air_separator_t2 ×1 | circuit ×4 |
| light:fac_wash_full | 无人洗矿线 | light:fac_washer | 放置 crusher ×1；放置 washer_t1 ×1；放置 熔炉 ×1；放置 漏斗 ×3 | 齿轮 ×4 |
| light:fac_casing34 | 三四档机壳 | light:fac_casing2、light:fac_bronze | 交付 casing_t3 或 casing_t4 ×2 | plate_aluminum ×8；rod_aluminum ×4 |
| light:fac_alloyer2 | 合金炉 T2 | light:fac_steel | 持有 alloyer_t2 ×1 | 经验 30 |
| light:fac_gold | 金锭 | light:fac_centrifuge2 | 持有 ingot_gold ×8 | 经验 30 |
| light:fac_platinum | 铂锭（可选） | light:fac_centrifuge2 | 持有 ingot_platinum ×4 | ingot_nickel ×8 |
| light:fac_fines | 回收碎粉 | light:fac_recycler | 机器产出 fines_iron ×16；机器产出 fines_copper ×16 | iron_rod ×4 |
| light:fac_mixed | 混料备货 | light:fac_mixer | 机器产出 mix_silicon_charge ×16；机器产出 mix_sulfur_coal ×16 | 经验 30 |
| light:fac_foundry | 铸造族控制器 T3（可选） | light:fac_cast_line | 持有 foundry_controller_t3 ×1 | circuit ×4 |
| light:fac_tower | 三层分馏塔（可选） | light:fac_fluid_cut | 持有 fractionator_t2 ×1 | iron_plate ×8 |
| light:fac_supply_steel | 供应钢锭 | light:fac_steel | 交付 ingot_steel ×32 | ingot_aluminum ×16 |
| light:fac_chem | 化工族控制器 T2（可选） | light:fac_fluid_cut、light:fac_casing2 | 持有 chem_controller_t2 ×1 | circuit ×4 |
| light:fac_recycle_loop | 回收回炉线（可选） | light:fac_recycler | 放置 recycler_t2 ×1；放置 漏斗 ×1；放置 熔炉 ×1 | 铁锭 ×5 |
| light:fac_auto_blend | 无人混料位（可选） | light:fac_mixer | 放置 mixer_t2 ×1；放置 储物箱 ×1；放置 漏斗 ×2 | 铁锭 ×5 |
| light:fac_crusher_top | 高档粉碎机（可选） | light:fac_crusher2、light:fac_casing34 | 持有 crusher_t3 或 crusher_t4 或 crusher_t5 ×1 | 经验 30 |
| light:fac_press_top | 高档冲压机（可选） | light:fac_press_up、light:fac_casing34 | 持有 press_t3 或 press_t4 或 press_t5 ×1 | 经验 30 |
| light:fac_asm_top | 装配机升档（可选） | light:fac_asm2、light:fac_casing34 | 持有 assembler_t3 或 assembler_t4 或 assembler_t5 或 assembler_t6 或 assembler_t7 ×1 | 经验 30 |
| light:fac_boule | 硅晶锭 | light:fac_alloyer2 | 持有 boule_silicon ×8 | wire ×4 |
| light:fac_titanium | 钛锭 | light:fac_alloyer2 | 持有 ingot_titanium ×16 | plate_titanium ×4 |
| light:fac_separator | 尾砂分离机 T3 | light:fac_casing34、light:fac_washed | 持有 separator_t3 ×1 | circuit ×4 |
| light:fac_components | 组件线控制器 T3（可选） | light:fac_casing34、light:fac_drive | 放置 component_line_controller_t3 ×1 | gear_bronze ×4 |
| light:fac_dense | 致密压缩机（可选） | light:fac_casing34 | 持有 dense_compressor ×1 | plate_titanium ×16；plate_tungsten ×16 |
| light:fac_alloyer3 | 合金炉 T3 | light:fac_titanium | 持有 alloyer_t3 ×1 | 经验 30 |
| light:fac_actuator | 执行件 T1 | light:fac_rod_stock、light:fac_casing34、light:fac_drive | 持有 actuator_t1 ×16 | gear_aluminum ×4 |
| light:fac_board5 | 五档控制板 | light:fac_drive、light:fac_boule、light:fac_titanium | 持有 control_board_t5 ×4 | plate_titanium ×4 |
| light:fac_dense_core | 铁铜致密核（可选） | light:fac_dense | 持有 dense_core_iron ×1；持有 dense_core_copper ×1 | plate_titanium ×16；plate_tungsten ×16 |
| light:fac_tungsten | 钨锭 | light:fac_alloyer3 | 持有 ingot_tungsten ×16 | plate_tungsten ×4 |
| light:fac_actuator4 | 执行件 T4 | light:fac_actuator、light:fac_casing34 | 持有 actuator_t4 ×4 | copper_plate ×4 |
| light:fac_bulk_drill | 批量钻机一型（可选） | light:fac_dense_core | 持有 bulk_drill_t1 ×1 | 经验 30 |
| light:fac_casing_top | 五档机壳（可选） | light:fac_casing34、light:fac_tungsten | 交付 casing_t5 ×2 | plate_titanium ×8；rod_titanium ×4 |
| light:fac_core_ready | 匠造核心备料 | light:fac_actuator4、light:fac_board5、light:fac_core_battery | 持有 actuator_t4 ×4；持有 control_board_t5 ×4；持有 battery_pack_t1 ×8 | rod_aluminum ×8 |
