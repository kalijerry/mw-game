# 电气时代：电机与电磁设备（machine:electric_motor）

共 17 个任务。本文件由任务数据生成，不要手改。

| 任务 | 标题 | 前置 | 完成条件 | 奖励 |
| --- | --- | --- | --- | --- |
| machine:bearing | 做轴承 |  | 持有 motor_bearing ×8 | grinding_ball ×4 |
| machine:motor_raw | 定转子装配 | machine:bearing、machine:motor_core、machine:winding_copper | 持有 motor_raw ×4 | iron_plate ×8 |
| machine:motor_constant | 动平衡和试车 | machine:motor_raw | 机器产出 motor_constant ×4 | cable_t3 ×4 |
| machine:motor_frame_al | 铝绕组电机 | machine:winding_aluminum、machine:motor_raw | 交付 winding_aluminum ×7 | iron_plate ×16 |
| machine:motor_hoist | 起重电机 | machine:motor_constant | 持有 motor_hoist ×2 | gear_brass ×4 |
| machine:motor_unit | 拆轴换电机 | machine:motor_constant | 放置 motor_unit ×1 | cable_t3 ×4 |
| machine:drive_motor | 电机进驱动件 | machine:motor_constant | 机器产出 drive_t4 ×8 | rubber_gasket ×4 |
| machine:motor_speed | 调速电机 | machine:motor_constant | 持有 motor_speed ×2 | vacuum_tube ×4 |
| machine:mag_separator | 装磁选机 | machine:motor_constant | 放置 magnetic_separator ×1 | wire ×16 |
| machine:lifting_magnet | 电磁吊具 | machine:motor_hoist | 持有 lifting_magnet ×2 | plate_steel ×8 |
| machine:motor_low_loss | 换低损耗铁芯 | machine:motor_unit、machine:motor_core_thin | 放置 motor_unit_low_loss ×1 | plate_aluminum ×4 |
| machine:motor_unit_rows | 给整排配电机 | machine:motor_unit | 放置 motor_unit ×8 | cable_t3 ×8 |
| machine:motor_heat | 热车间电机 | machine:motor_unit、machine:winding_heat | 放置 motor_unit_heat ×1 | plate_brass ×4 |
| machine:drive_speed | 调速驱动件 | machine:motor_speed、machine:drive_motor | 机器产出 drive_t5 ×4 | gear_titanium ×2 |
| machine:mag_slag | 磁选炉渣 | machine:mag_separator | 机器产出 iron_dust ×16，用slag | slag ×16 |
| machine:motor_supply | 电机供货（可选） | machine:motor_unit_rows | 交付 motor_constant ×16 | plate_brass ×16 |
| machine:motor_furnace | 炉旁电机 | machine:motor_heat、machine:winding_silicone | 放置 motor_unit_furnace ×1 | firebrick ×8 |
