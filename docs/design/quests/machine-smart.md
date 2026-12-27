# 智能时代（machine:smart）

共 34 个任务。本文件由任务数据生成，不要手改。

| 任务 | 标题 | 前置 | 完成条件 | 奖励 |
| --- | --- | --- | --- | --- |
| machine:smart_foundry | 五档铸造厂 |  | 放置 foundry_controller_t5 ×1 | 钨矿 ×16 |
| machine:tungsten_ore | 远域的钨 |  | 持有 钨矿 ×64 | powder_sulfur ×16 |
| machine:robot_terminal | 机器人厂 | machine:component_line_t6 | 放置 plant_terminal_robot ×1 | plate_steel ×32 |
| machine:tungsten_concentrate | 钨精矿 | machine:tungsten_ore | 持有 tungsten_concentrate ×32 | powder_sulfur ×32 |
| machine:robot_floor | 防静电地板 | machine:robot_terminal | 放置 plant_esd_floor ×1 | plate_plastic ×8 |
| machine:robot_winder | 电机绕线机 | machine:robot_terminal | 放置 rb_winder_t6 ×1 | wire ×64 |
| machine:robot_reducer_bench | 减速器装配台 | machine:robot_terminal | 放置 rb_reducer_bench_t6 ×1 | gear_steel ×32 |
| machine:tungsten_oxide | 硫液浸出 | machine:tungsten_concentrate | 放置 chem_controller_t5 ×1；持有 tungsten_oxide ×32 | 钨矿 ×16 |
| machine:robot_servo | 伺服电机 | machine:robot_winder | 持有 servo_motor ×16 | plate_steel ×16 |
| machine:robot_reducer | 关节减速器 | machine:robot_reducer_bench | 持有 joint_reducer ×16 | rod_steel ×16 |
| machine:tungsten_reduction | 氢还原 | machine:smart_foundry、machine:tungsten_oxide | 持有 powder_tungsten ×32 | 钨矿 ×32 |
| machine:robot_dispatch | 调度控制器 | machine:control_board_t6 | 放置 dispatch_controller ×1 | control_cable ×32 |
| machine:robot_joint_line | 关节装配线 | machine:robot_servo、machine:robot_reducer | 放置 rb_joint_line_t6 ×1 | control_board_t5 ×2 |
| machine:robot_head_bench | 感知头装配台 | machine:robot_terminal | 放置 rb_head_bench_t6 ×1 | 玻璃 ×16 |
| machine:tungsten_sinter | 氮气烧结 | machine:tungsten_reduction | 持有 ingot_tungsten ×32 | 经验 20 |
| machine:robot_joint_stock | 关节备货 | machine:robot_joint_line | 交付 joint_module ×64 | plate_aluminum ×32 |
| machine:robot_head | 感知头 | machine:robot_head_bench | 持有 sensor_head ×4 | plate_plastic ×8 |
| machine:tungsten_forming | 熔铸成形 | machine:tungsten_sinter | 持有 plate_tungsten ×16；持有 rod_tungsten ×8；持有 gear_tungsten ×4 | casing_t5 ×2 |
| machine:robot_carrier_line | 搬运机总装线 | machine:robot_joint_stock、machine:robot_head | 放置 rb_carrier_line_t6 ×1 | plate_aluminum ×16 |
| machine:robot_builder_line | 施工机总装线 | machine:robot_joint_stock、machine:robot_head | 放置 rb_builder_line_t6 ×1 | plate_steel ×32 |
| machine:robot_coil_printer | 线圈印刷机 | machine:robot_joint_line | 放置 rb_coil_printer_t7 ×1 | copper_foil ×16 |
| machine:casing_t6 | 六档机壳 | machine:tungsten_forming | 持有 casing_t6 ×4 | circuit ×16 |
| machine:tungsten_bulk | 钨线扩产（可选） | machine:tungsten_forming | 交付 plate_tungsten ×256 | 经验 60 |
| machine:robot_carrier_cage | 悬停调试笼 | machine:robot_carrier_line | 放置 rb_carrier_cage_t6 ×1 | wire ×32 |
| machine:robot_builder_course | 行走调试道 | machine:robot_builder_line | 放置 rb_builder_course_t6 ×1 | joint_module ×4 |
| machine:robot_direct_joint | 直驱关节台 | machine:robot_coil_printer | 放置 rb_direct_joint_t7 ×1 | resin ×16 |
| machine:component_line_t6 | 六档组件线 | machine:casing_t6 | 放置 component_line_controller_t6 ×1 | control_board_t5 ×4 |
| machine:robot_carrier | 第一台搬运机 | machine:robot_carrier_cage | 持有 robot_carrier ×1 | battery_pack_t2 ×1 |
| machine:robot_builder | 第一台施工机 | machine:robot_builder_course | 持有 robot_builder ×1 | joint_module ×8 |
| machine:control_board_t6 | 六档控制板 | machine:component_line_t6 | 持有 control_board_t6 ×8 | rod_tungsten ×8 |
| machine:drive_t6 | 六档驱动件 | machine:component_line_t6 | 持有 drive_t6 ×8 | 经验 40 |
| machine:robot_fleet | 扩充工程队 | machine:robot_carrier | 交付 robot_carrier ×8 | joint_module ×16 |
| machine:robot_depot | 工程仓 | machine:robot_builder | 放置 work_depot ×1 | plate_steel ×16 |
| machine:robot_command | 指挥台 | machine:robot_depot | 放置 command_post ×1 | control_board_t5 ×2 |
