# 跃迁门（endgame:beyond_gate）

共 30 个任务。本文件由任务数据生成，不要手改。

| 任务 | 标题 | 前置 | 完成条件 | 奖励 |
| --- | --- | --- | --- | --- |
| endgame:fuel_synth | 燃料合成器 |  | 放置 star_fuel_synthesizer ×1 | 硫磺 ×32 |
| endgame:goods_structure | 结构段备料 |  | 放置 concrete ×64；持有 profile_aluminum ×32；持有 substrate_glass ×16 | iron_plate ×32 |
| endgame:goods_power | 能源段备料 |  | 持有 copper_busbar ×32；持有 battery_pack_t2 ×4；放置 solar_panel_t3 ×4；持有 plate_rubber ×32 | 铁锭 ×64 |
| endgame:goods_control | 控制段备料 |  | 持有 ic_g4 ×8；持有 control_board_t5 ×8；持有 display_panel_fine ×4；持有 server_node ×2 | 铜锭 ×64 |
| endgame:goods_assembly | 施工段备料 |  | 持有 robot_builder ×1；持有 robot_carrier ×1；持有 rocket_carrier ×1 |  |
| endgame:fuel | 星核燃料 | endgame:fuel_synth | 持有 star_core_fuel ×12 | 煤块 ×32 |
| endgame:warp_truss | 门架桁段 | endgame:goods_structure | 放置 foundry_controller_t5 ×1；持有 warp_truss ×1 | 煤块 ×64 |
| endgame:warp_bus | 镀银主母排 | endgame:goods_power | 放置 chem_controller_t5 ×1；持有 warp_bus ×1 | 铜锭 ×64 |
| endgame:warp_logic | 主控逻辑柜 | endgame:goods_control | 持有 warp_logic ×1 | 铜锭 ×64 |
| endgame:warp_aligner | 对准传感环 | endgame:goods_assembly | 持有 warp_aligner ×1 | iron_plate ×32 |
| endgame:gate_core | 跃迁门核心 | endgame:fuel | 放置 warp_gate_core ×1 |  |
| endgame:warp_footing | 减振门座 | endgame:goods_structure | 放置 mixer_t4 ×1；持有 warp_footing ×1 | 细沙 ×64 |
| endgame:warp_reserve | 起动电池柜 | endgame:goods_power | 持有 warp_reserve ×1 | 铁锭 ×64 |
| endgame:warp_field_board | 场控板组 | endgame:goods_control | 持有 warp_field_board ×1 |  |
| endgame:warp_rigger | 装校臂组 | endgame:goods_assembly | 持有 warp_rigger ×1 |  |
| endgame:warp_ring_rail | 导向环轨 | endgame:goods_structure | 持有 warp_ring_rail ×1 | iron_plate ×32 |
| endgame:warp_trickle | 常备光伏翼 | endgame:goods_power | 持有 warp_trickle ×1 |  |
| endgame:warp_console | 操作台 | endgame:goods_control | 持有 warp_console ×1 | 铁锭 ×64 |
| endgame:warp_hauler | 段件转运台 | endgame:goods_assembly | 持有 warp_hauler ×1 | 煤块 ×64 |
| endgame:warp_window | 镀银观察窗 | endgame:goods_structure | 持有 warp_window ×1 |  |
| endgame:warp_fuel_gland | 燃料密封舱 | endgame:goods_power、endgame:fuel | 持有 warp_fuel_gland ×1 | 煤块 ×64 |
| endgame:warp_solver | 浸没解算柜 | endgame:goods_control | 持有 warp_solver ×1 |  |
| endgame:warp_pusher | 就位推进组 | endgame:goods_assembly | 持有 warp_pusher ×1 | 硫磺 ×32 |
| endgame:seg_structure | 结构段 | endgame:warp_truss、endgame:warp_footing、endgame:warp_ring_rail、endgame:warp_window、endgame:casing_t7、endgame:stellar | 持有 warp_seg_structure ×1 | 煤块 ×64 |
| endgame:seg_power | 能源段 | endgame:warp_bus、endgame:warp_reserve、endgame:warp_trickle、endgame:warp_fuel_gland、endgame:drive_t7、endgame:stellar | 持有 warp_seg_power ×1 |  |
| endgame:seg_control | 控制段 | endgame:warp_logic、endgame:warp_field_board、endgame:warp_console、endgame:warp_solver、endgame:control_t7、endgame:stellar | 持有 warp_seg_control ×1 |  |
| endgame:seg_assembly | 施工段 | endgame:warp_aligner、endgame:warp_rigger、endgame:warp_hauler、endgame:warp_pusher、endgame:actuator_t7、endgame:stellar | 持有 warp_seg_assembly ×1 |  |
| endgame:gate_checks | 四段验收 | endgame:seg_structure、endgame:seg_power、endgame:seg_control、endgame:seg_assembly、endgame:gate_core | gate:segment_checked ×4 | 铁锭 ×64 |
| endgame:gate_trial | 试点火 | endgame:gate_checks、endgame:fuel | gate:trial ×1 | 煤块 ×64 |
| endgame:ignite | 点火 | endgame:gate_trial | 持有 medal_warp_gate ×1 |  |
