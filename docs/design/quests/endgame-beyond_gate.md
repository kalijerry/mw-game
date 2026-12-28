# 跃迁门（endgame:beyond_gate）

共 46 个任务。本文件由任务数据生成，不要手改。

| 任务 | 标题 | 前置 | 完成条件 | 奖励 |
| --- | --- | --- | --- | --- |
| endgame:fuel_synth | 燃料合成器 |  | 放置 star_fuel_synthesizer ×1 | 硫磺 ×32 |
| endgame:goods_structure | 承力扇区备料 |  | 放置 concrete ×64；持有 profile_aluminum ×32；持有 substrate_glass ×16 | iron_plate ×32 |
| endgame:goods_power | 供能扇区备料 |  | 持有 copper_busbar ×32；持有 battery_pack_t2 ×4；放置 solar_panel_t3 ×4；持有 plate_rubber ×32 | 铁锭 ×64 |
| endgame:goods_control | 控制扇区备料 |  | 持有 ic_g4 ×8；持有 control_board_t5 ×8；持有 display_panel_fine ×4；持有 server_node ×2 | 铜锭 ×64 |
| endgame:goods_assembly | 工装备料 |  | 持有 robot_builder ×1；持有 robot_carrier ×1；持有 rocket_carrier ×1 |  |
| endgame:fuel | 星核燃料 | endgame:fuel_synth | 持有 star_core_fuel ×12 | 煤块 ×32 |
| endgame:warp_truss | 门架桁段 | endgame:goods_structure | plant:output/steel/warp_truss ×1 | 煤块 ×64 |
| endgame:warp_bus | 镀银主母排 | endgame:goods_power | plant:output/copper/warp_bus ×1 | 铜锭 ×64 |
| endgame:warp_logic | 主控逻辑柜 | endgame:goods_control | plant:output/pack/warp_logic ×1 | 铜锭 ×64 |
| endgame:warp_aligner | 对准传感环 | endgame:goods_assembly | plant:output/robot/warp_aligner ×1 | iron_plate ×32 |
| endgame:gate_core | 跃迁门核心 | endgame:fuel | 放置 warp_gate_core ×1 |  |
| endgame:warp_footing | 减振门座 | endgame:goods_structure | plant:output/cement/warp_footing ×1 | 细沙 ×64 |
| endgame:warp_reserve | 起动电池柜 | endgame:goods_power | plant:output/battery/warp_reserve ×1 | 铁锭 ×64 |
| endgame:warp_field_board | 场控板组 | endgame:goods_control | plant:output/pcb/warp_field_board ×1 |  |
| endgame:warp_rigger | 装校臂组 | endgame:goods_assembly | plant:output/robot/warp_rigger ×1 |  |
| endgame:warp_ring_rail | 导向环轨 | endgame:goods_structure | plant:output/alum/warp_ring_rail ×1 | iron_plate ×32 |
| endgame:warp_trickle | 常备光伏翼 | endgame:goods_power | plant:output/solar/warp_trickle ×1 |  |
| endgame:warp_console | 操作台 | endgame:goods_control | plant:output/display/warp_console ×1 | 铁锭 ×64 |
| endgame:warp_hauler | 扇区转运车 | endgame:goods_assembly | plant:output/car/warp_hauler ×1 | 煤块 ×64 |
| endgame:warp_window | 镀银观察窗 | endgame:goods_structure | plant:output/glass/warp_window ×1 |  |
| endgame:warp_fuel_gland | 燃料密封舱 | endgame:goods_power、endgame:fuel | plant:output/refinery/warp_fuel_gland ×1 | 煤块 ×64 |
| endgame:warp_solver | 浸没解算柜 | endgame:goods_control | plant:output/data/warp_solver ×1 |  |
| endgame:warp_pusher | 就位推进组 | endgame:goods_assembly | plant:output/rocket/warp_pusher ×1 | 硫磺 ×32 |
| endgame:warp_hull | 耐压舱段 | endgame:goods_structure | plant:output/ship/warp_hull ×1 | plate_titanium ×16 |
| endgame:warp_cold | 超纯冷源橇 | endgame:goods_power | plant:output/water/warp_cold ×1 | plate_titanium ×16 |
| endgame:warp_grating | 基准光栅 | endgame:goods_control | plant:output/wafer/warp_grating ×1 | plate_titanium ×16 |
| endgame:warp_lifter | 高空吊装机组 | endgame:goods_assembly | plant:output/air/warp_lifter ×1 | plate_titanium ×16 |
| endgame:sector_bearing | 承力扇区 | endgame:warp_truss、endgame:warp_footing、endgame:warp_ring_rail、endgame:warp_window、endgame:warp_hull、endgame:casing_t7、endgame:bearing | 持有 warp_sector_bearing_a ×1 | 煤块 ×64 |
| endgame:sector_power | 供能扇区 | endgame:warp_bus、endgame:warp_reserve、endgame:warp_trickle、endgame:warp_fuel_gland、endgame:warp_cold、endgame:drive_t7、endgame:magnet | 持有 warp_sector_power_a ×1 | 铁锭 ×64 |
| endgame:sector_control | 控制扇区 | endgame:warp_logic、endgame:warp_field_board、endgame:warp_console、endgame:warp_solver、endgame:warp_grating、endgame:control_t7、endgame:magnet | 持有 warp_sector_control_a ×1 | 铜锭 ×64 |
| endgame:gate_crane | 跃迁门吊机 | endgame:gate_core | 放置 gate_crane ×1 | cable_t5 ×8 |
| endgame:down_parts | 降档件 | endgame:sector_bearing | 持有 warp_truss_b ×3 | 细沙 ×64 |
| endgame:hoist | 第一段上环 | endgame:sector_bearing、endgame:gate_crane | gate:segment_hoisted ×1 | plate_titanium ×16 |
| endgame:sector_mixed | 混档扇区 | endgame:down_parts | 持有 warp_sector_power_m ×1 | iron_plate ×32 |
| endgame:sector_whole | 整段发运 | endgame:sector_mixed | haul:delivered/warp_bearing ×1 | iron_plate ×32 |
| endgame:site_rail | 工地轨道 | endgame:sector_mixed | 持有 gate_rail ×16 | iron_plate ×32 |
| endgame:gate_chiller | 冷源车 | endgame:hoist | 放置 gate_chiller ×1 | 煤块 ×32 |
| endgame:gate_checks | 单独试四段 | endgame:hoist、endgame:gate_chiller | gate:segment_checked ×4 | 铁锭 ×64 |
| endgame:gate_trial | 试点火 | endgame:calibrate、endgame:fuel | gate:trial ×1 | 煤块 ×64 |
| endgame:ignite | 点火 | endgame:gate_trial | 持有 medal_warp_gate ×1 |  |
| endgame:sector_low | 乙档扇区 | endgame:sector_mixed | 持有 warp_sector_control_b ×1 | 铜锭 ×32 |
| endgame:surge_bank | 蓄能快充 | endgame:calibrate | 放置 gate_surge_bank ×1 | cable_t5 ×16 |
| endgame:sector_whole_power | 整段供能段 | endgame:sector_whole | haul:delivered/warp_power ×1 | iron_plate ×32 |
| endgame:calibrate | 合环 | endgame:gate_checks、endgame:sector_power、endgame:sector_control | gate:calibrated ×1 | 硫磺 ×32 |
| endgame:voyage | 首航 | endgame:ignite | gate:voyage ×1 | star_fuel_feedstock ×100 |
| endgame:voyage_top | 远航合同 | endgame:voyage | gate:voyage ×8 | stellar_particle ×2 |
