# 电气时代：锻造与总装（machine:electric_driveworks）

共 20 个任务。本文件由任务数据生成，不要手改。

| 任务 | 标题 | 前置 | 完成条件 | 奖励 |
| --- | --- | --- | --- | --- |
| machine:forge_furnace | 装锻造加热炉 |  | 放置 forge_furnace_t3 ×1 | ingot_steel ×8 |
| machine:die_press | 装模锻压力机 | machine:forge_furnace | 放置 die_press_t3 ×1 | plate_steel ×8 |
| machine:forging_die | 做一副锻模 | machine:die_press | 持有 forging_die ×4 | rod_steel ×4 |
| machine:overburnt | 猛火快烧 | machine:forge_furnace | 交付 billet_overburnt ×4 | coke ×8 |
| machine:forging | 模锻钢件 | machine:forging_die | 交付 forging_steel ×32 | ingot_steel ×4 |
| machine:quench_oil | 熬淬火油 |  | 机器产出 quench_oil 2000 毫升 | 滤布 ×2 |
| machine:forging_upset | 镦拔提高锻比 | machine:forging | 交付 forging_upset ×8 | ingot_steel ×8 |
| machine:heat_treat | 装热处理炉 | machine:forging、machine:quench_oil | 放置 heat_treat_t3 ×1 | coke ×8 |
| machine:housing | 加工箱体 |  | 持有 housing_machined ×4 | ingot_aluminum ×4 |
| machine:shaft_tempered | 调质轴 | machine:heat_treat | 交付 shaft_tempered ×8 | ball_bearing ×4 |
| machine:gear_ground | 渗碳磨齿 | machine:heat_treat | 交付 gear_ground ×8 | grinding_ball ×4 |
| machine:gear_hobbed | 调质滚齿 | machine:heat_treat | 持有 gear_hobbed ×8 | iron_plate ×8 |
| machine:welded_housing | 焊接箱体 | machine:housing | 放置 case_welder_t4 ×1；交付 housing_weldment ×7 | rod_steel ×4 |
| machine:guide_rail | 磨导轨 | machine:forging | 持有 guide_rail ×8 | lead_screw ×2 |
| machine:gearbox | 装减速箱 | machine:gear_ground、machine:shaft_tempered、machine:housing | 持有 gearbox_t4 ×4 | rubber_gasket ×4 |
| machine:coupling_brake | 联轴器和制动器 | machine:forging | 持有 coupling_t4 ×4 | rubber_gasket ×4 |
| machine:shaft_hardened | 做耐磨轴 | machine:forging_upset、machine:heat_treat | 交付 shaft_hardened ×4 | coke ×8 |
| machine:actuator_t4 | 总装四档执行件 | machine:guide_rail、machine:shaft_tempered | 交付 actuator_t4 ×8 | shaft_tempered ×2 |
| machine:drive_t4 | 总装四档驱动件 | machine:gearbox、machine:coupling_brake | 交付 drive_t4 ×4 | motor_constant ×1 |
| machine:casing_t4 | 总装四档机壳 | machine:housing | 持有 casing_t4 ×4 | plate_aluminum ×8 |
