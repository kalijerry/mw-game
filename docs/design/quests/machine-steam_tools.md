# 蒸汽时代：机床与精度（machine:steam_tools）

共 9 个任务。本文件由任务数据生成，不要手改。

| 任务 | 标题 | 前置 | 完成条件 | 奖励 |
| --- | --- | --- | --- | --- |
| machine:coolant | 配切削液 |  | 机器产出 cutting_coolant 4000 毫升 | lye ×4 |
| machine:mill_g1 | 装一级铣床 | machine:coolant | 放置 mill_g1 ×1 | iron_plate ×8 |
| machine:milled_bed | 铣床身 | machine:mill_g1 | 机器产出 milled_bed ×2 | iron_plate ×8 |
| machine:grinder_g1 | 装一级磨床 | machine:milled_bed | 放置 grinder_g1 ×1 | grinding_ball ×4 |
| machine:gauge_block | 磨量块 | machine:grinder_g1 | 机器产出 gauge_block ×8 | plate_steel ×4 |
| machine:ground_bed | 磨床身 | machine:grinder_g1 | 机器产出 ground_bed ×2 | plate_steel ×4 |
| machine:lead_screw | 车丝杠再精磨 | machine:grinder_g1 | 机器产出 lead_screw ×2 | rod_steel ×4 |
| machine:grinder_g2 | 装二级磨床 | machine:ground_bed、machine:lead_screw | 放置 grinder_g2 ×1 | grinding_ball ×8 |
| machine:mill_g2 | 装二级铣床（可选） | machine:ground_bed、machine:lead_screw | 放置 mill_g2 ×1 | gear_brass ×4 |
