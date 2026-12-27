# 电气时代：挂具线与前处理（machine:electric_pretreat）

共 8 个任务。本文件由任务数据生成，不要手改。

| 任务 | 标题 | 前置 | 完成条件 | 奖励 |
| --- | --- | --- | --- | --- |
| machine:pickle_bath | 配酸洗液 |  | 机器产出 pickle_bath ×8 | powder_sulfur ×8 |
| machine:degrease_tank | 焊脱脂槽 | machine:pickle_bath | 放置 degrease_tank ×1 | lye ×4 |
| machine:pickle_tank | 衬铅酸洗槽 | machine:degrease_tank | 放置 pickle_tank ×1 | plate_lead ×4 |
| machine:rinse_tank | 装水洗槽 | machine:pickle_tank | 放置 rinse_tank ×2 | pipe ×4 |
| machine:rack_hoist | 架行车 | machine:rinse_tank | 放置 rack_hoist ×1 | rod_steel ×4 |
| machine:anode_line | 排直一条线 | machine:rack_hoist | 放置 zinc_bath ×1 | cable_t3 ×2 |
| machine:second_hoist | 加第二台行车（可选） | machine:anode_line | 持有 rack_hoist ×2 | gear_brass ×4 |
| machine:spent_pickle | 酸洗废液再生 | machine:anode_line | 机器产出 iron_salt ×8 | pickle_bath ×4 |
