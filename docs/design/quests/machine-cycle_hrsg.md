# 联合循环（machine:cycle_hrsg）

共 9 个任务。本文件由任务数据生成，不要手改。

| 任务 | 标题 | 前置 | 完成条件 | 奖励 |
| --- | --- | --- | --- | --- |
| machine:cycle_double_build | 造双压锅炉 |  | 持有 hrsg_double_t3 ×1 | cable_t2 ×32 |
| machine:cycle_double_place | 贴着发电机 | machine:cycle_double_build | 放置 hrsg_double_t3 ×1 | 齿轮 ×32 |
| machine:cycle_double_line | 一机一炉 | machine:cycle_double_place | 交付 hrsg_double_t3 ×3 | iron_plate ×64 |
| machine:cycle_triple_build | 造三压锅炉 | machine:cycle_double_place | 持有 hrsg_triple_t4 ×1 | cable_t3 ×32 |
| machine:cycle_feed | 燃料跟上 | machine:cycle_double_line | 交付 煤块 ×128 | circuit ×16 |
| machine:cycle_triple_place | 长期满发 | machine:cycle_triple_build | 放置 hrsg_triple_t4 ×1 | circuit ×16 |
| machine:cycle_peaking | 调峰留双压 | machine:cycle_feed | 持有 battery_t2 或 battery_t3 ×4 | 齿轮 ×64 |
| machine:cycle_triple_bank | 基荷机组 | machine:cycle_triple_place | 交付 hrsg_triple_t4 ×2 | circuit ×32 |
| machine:cycle_evacuate | 送出去 | machine:cycle_triple_bank、machine:cycle_peaking | 交付 cable_t3 ×96 | cable_t4 ×16 |
