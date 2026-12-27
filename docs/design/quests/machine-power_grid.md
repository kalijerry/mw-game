# 电网与控制（machine:power_grid）

共 12 个任务。本文件由任务数据生成，不要手改。

| 任务 | 标题 | 前置 | 完成条件 | 奖励 |
| --- | --- | --- | --- | --- |
| machine:first_cable | 铺网 |  | 放置 energy_port_t1_w1 或 energy_port_t1_w2 或 energy_port_t1_w4 ×8 | copper_plate ×8 |
| machine:drive_shaft | 传动轴 | machine:first_cable | 放置 传动轴 ×4 | 铁锭 ×4 |
| machine:bus_relay | 母线中继 | machine:busbar、machine:priority | 放置 busbar_relay_t4 或 busbar_relay_t6 或 busbar_relay_t7 ×1 | ingot_steel ×4 |
| machine:transformer | 升档输电 | machine:first_cable | 放置 transformer_t1 或 transformer_t2 或 transformer_t3 或 transformer_t4 或 transformer_t5 或 transformer_t6 或 transformer_t7 ×1 | copper_plate ×8 |
| machine:meter | 量一量 | machine:first_cable | 放置 grid_meter ×1 | 经验 10 |
| machine:gearbox | 齿轮箱转向 | machine:drive_shaft | 放置 齿轮箱 ×1 | iron_plate ×4 |
| machine:switch | 分区开关 | machine:transformer | 放置 grid_switch ×1 | copper_plate ×8 |
| machine:outage | 断电记录 | machine:meter | 放置 outage_recorder ×1 | iron_plate ×4 |
| machine:alarm | 告警（可选） | machine:outage | 放置 alarm_lamp 或 alarm_horn ×1 | 经验 5 |
| machine:busbar | 母线干线 | machine:transformer | 放置 busbar_t4 ×4；放置 busbar_terminal_t1 或 busbar_terminal_t2 或 busbar_terminal_t3 或 busbar_terminal_t4 ×2 | copper_plate ×8 |
| machine:diode | 单向阀 | machine:switch | 放置 grid_diode ×1 | 经验 15 |
| machine:priority | 出力次序 | machine:switch | 放置 charge_priority_controller ×1 | 经验 15 |
