# 全厂统筹（endgame:beyond_works）

共 24 个任务。本文件由任务数据生成，不要手改。

| 任务 | 标题 | 前置 | 完成条件 | 奖励 |
| --- | --- | --- | --- | --- |
| endgame:works_card | 厂务联络卡 |  | 持有 works_link_card ×4 | iron_plate ×16 |
| endgame:capsule_shell | 胶囊壳坯 |  | 持有 capsule_shell ×8 | iron_plate ×16 |
| endgame:capsule_beacon | 胶囊信标 |  | 持有 capsule_beacon ×8 | iron_plate ×16 |
| endgame:works_gate | 厂务口 | endgame:works_card | 放置 works_gate ×2 | cable_t5 ×4 |
| endgame:works_solver | 排程核 | endgame:works_card | 持有 works_solver ×1 | ic_g2 ×4 |
| endgame:capsule_small | 一号物料胶囊 | endgame:capsule_shell、endgame:capsule_beacon | 持有 bulk_capsule_t5 ×4 | 煤块 ×32 |
| endgame:launch_rail | 投送导轨 |  | 持有 launch_rail ×1 | iron_plate ×16 |
| endgame:works_desk | 统筹台 | endgame:works_gate、endgame:works_solver | 放置 works_desk ×1 | iron_plate ×32 |
| endgame:packer | 物料打包器 | endgame:capsule_small、endgame:launch_rail | 放置 bulk_packer ×1 | cable_t5 ×4 |
| endgame:catch_ring | 接舱环 |  | 持有 catch_ring ×1 | iron_plate ×16 |
| endgame:works_first | 第一张总单 | endgame:works_desk | works:order_done ×1 | 煤块 ×64 |
| endgame:unpacker | 物料拆包器 | endgame:packer、endgame:catch_ring | 放置 bulk_unpacker ×1 | cable_t5 ×4 |
| endgame:works_split | 几座厂分一张单 | endgame:works_first | works:order_done ×8 | ingot_steel ×32 |
| endgame:supply_first | 第一颗胶囊到站 | endgame:unpacker | supply:landed ×1 | 煤块 ×64 |
| endgame:capsule_mid | 二号物料胶囊 | endgame:supply_first | 持有 bulk_capsule_t6 ×2 | 煤块 ×32 |
| endgame:works_bottleneck | 最慢的一环 | endgame:works_split | works:bottleneck ×1 | ingot_steel ×48 |
| endgame:supply_line | 外域供料线 | endgame:supply_first | supply:landed ×16 | ingot_steel ×32 |
| endgame:capsule_large | 三号物料胶囊 | endgame:capsule_mid | 交付 bulk_capsule_t7 ×1 | bulk_capsule_t6 ×1 |
| endgame:package_structure | 结构总包 | endgame:works_split | 交付 plate_steel ×256；交付 profile_aluminum ×64；交付 substrate_glass ×32 | ingot_titanium ×8 |
| endgame:package_power | 电力总包 | endgame:works_bottleneck | 交付 copper_busbar ×128；交付 battery_pack_t2 ×16；交付 pv_cell ×64 | ingot_titanium ×8 |
| endgame:package_control | 控制总包 | endgame:works_bottleneck | 交付 ic_g3 ×16；交付 display_panel ×16；交付 control_board_t5 ×8 | ic_g2 ×16 |
| endgame:package_robot | 装备总包 | endgame:supply_line、endgame:works_bottleneck | 交付 joint_module ×16；交付 actuator_t5 ×8 | ingot_titanium ×16 |
| endgame:works_daily | 日常排产 | endgame:package_structure | works:order_done ×4 | 煤块 ×32 |
| endgame:supply_daily | 日常供料 | endgame:supply_line | supply:landed ×8 | 铁锭 ×32 |
