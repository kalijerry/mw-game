# 蒸汽时代：标准件与车间（machine:steam_parts）

共 16 个任务。本文件由任务数据生成，不要手改。

| 任务 | 标题 | 前置 | 完成条件 | 奖励 |
| --- | --- | --- | --- | --- |
| machine:drill_g1 | 装一级钻床 |  | 放置 drill_g1 ×1 | rod_steel ×4 |
| machine:filter_coolant | 过滤切削液 | machine:drill_g1 | 交付 滤布 ×4 | lye ×4 |
| machine:piston | 车活塞再磨 | machine:grinder_g1 | 机器产出 ground_piston ×16 | rod_steel ×8 |
| machine:sleeve | 车钻滑动轴承 | machine:drill_g1 | 机器产出 sleeve_bearing ×8 | 铜锭 ×4 |
| machine:ball_bearing | 磨滚动轴承 | machine:grinder_g1 | 机器产出 ball_bearing ×16 | grinding_ball ×8 |
| machine:liner | 钻缸套 | machine:drill_g1 | 机器产出 cylinder_liner ×16 | pipe ×4 |
| machine:flange | 标准法兰 | machine:drill_g1 | 机器产出 standard_flange ×16 | plate_steel ×8 |
| machine:motor_bearing | 轴承进电机 | machine:ball_bearing | 交付 motor_bearing ×8 | rod_steel ×8 |
| machine:limit_gauge | 做卡规 | machine:gauge_block | 机器产出 limit_gauge ×2 | rod_steel ×4 |
| machine:shaft | 标准键轴 | machine:gauge_block、machine:mill_g1 | 机器产出 standard_shaft ×8 | rod_steel ×8 |
| machine:steel_chips | 钢屑回炉（可选） | machine:flange | 持有 steel_chips ×12 | coke ×4 |
| machine:sorted_fit | 分组配缸 | machine:piston、machine:liner、machine:limit_gauge | 交付 matched_piston ×16 | plate_brass ×8 |
| machine:flow_line | 排一条流水线（可选） | machine:mill_g1、machine:grinder_g1 | 放置 lathe_t1 ×1 | cable_t1 ×4 |
| machine:tool_group | 同种机床排成群（可选） | machine:drill_g1 | 持有 drill_g1 ×2 | gear_brass ×4 |
| machine:precision_engine | 标准件装蒸汽机 | machine:sorted_fit、machine:shaft、machine:flange | 持有 steam_engine_t1 ×1 | sleeve_bearing ×8 |
| machine:precision_loco | 标准件装机车（可选） | machine:precision_engine、machine:ball_bearing | 交付 rail_loco_steam ×1 | firebrick ×8 |
