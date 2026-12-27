# 跃迁门（endgame:beyond_gate）

共 12 个任务。本文件由任务数据生成，不要手改。

| 任务 | 标题 | 前置 | 完成条件 | 奖励 |
| --- | --- | --- | --- | --- |
| endgame:fuel_synth | 燃料合成器 |  | 放置 star_fuel_synthesizer ×1 | 硫磺 ×32 |
| endgame:goods_control | 控制段备料 |  | 持有 ic_g4 ×8；持有 control_board_t5 ×8；持有 display_panel_fine ×4；持有 server_node ×2 | 铜锭 ×64 |
| endgame:fuel | 星核燃料 | endgame:fuel_synth | 持有 star_core_fuel ×12 | 煤块 ×32 |
| endgame:seg_control | 控制段 | endgame:goods_control、endgame:control_t7、endgame:stellar | 持有 warp_seg_control ×1 |  |
| endgame:goods_structure | 结构段备料 |  | 放置 concrete ×64；持有 profile_aluminum ×32；持有 substrate_glass ×16 | iron_plate ×32 |
| endgame:goods_assembly | 施工段备料 |  | 持有 robot_builder ×1；持有 robot_carrier ×1；持有 rocket_carrier ×1 |  |
| endgame:seg_structure | 结构段 | endgame:goods_structure、endgame:casing_t7、endgame:stellar | 持有 warp_seg_structure ×1 | 煤块 ×64 |
| endgame:seg_assembly | 施工段 | endgame:goods_assembly、endgame:actuator_t7、endgame:stellar | 持有 warp_seg_assembly ×1 |  |
| endgame:goods_power | 能源段备料 |  | 持有 copper_busbar ×32；持有 battery_pack_t2 ×4；放置 solar_panel_t3 ×4；持有 plate_rubber ×32 | 铁锭 ×64 |
| endgame:gate_core | 跃迁门核心 | endgame:fuel | 放置 warp_gate_core ×1 |  |
| endgame:seg_power | 能源段 | endgame:goods_power、endgame:drive_t7、endgame:fuel、endgame:stellar | 持有 warp_seg_power ×1 |  |
| endgame:ignite | 点火 | endgame:seg_structure、endgame:seg_power、endgame:seg_control、endgame:seg_assembly、endgame:gate_core | 持有 medal_warp_gate ×1 |  |
