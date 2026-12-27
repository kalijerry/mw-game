# 陶瓷粉体与成形（machine:ceramic_powder）

共 14 个任务。本文件由任务数据生成，不要手改。

| 任务 | 标题 | 前置 | 完成条件 | 奖励 |
| --- | --- | --- | --- | --- |
| machine:cer_hall | 开陶瓷车间 |  | 放置 plant_terminal_ceramic ×1 | plate_steel ×16 |
| machine:cer_hood | 装除尘罩 | machine:cer_hall | 放置 cer_dust_hood ×1 | 玻璃 ×16 |
| machine:cer_sin | 氮化硅粉 | machine:cer_hall | 持有 cer_sin_powder ×8 | powder_silicon ×8 |
| machine:cer_sic | 碳化硅粉 | machine:cer_hall | 持有 cer_sic_powder ×8 | coke ×8 |
| machine:cer_zr | 氧化锆粉 | machine:cer_hall | 持有 cer_zr_powder ×4 | lye ×4 |
| machine:cer_granule | 球磨造粒 | machine:cer_sin、machine:cer_hood | 持有 cer_sin_granule ×8 | resin ×4 |
| machine:cer_slurry | 制流延浆 | machine:cer_zr、machine:cer_hood | 持有 cer_zr_slurry ×4 | resin ×4 |
| machine:cer_iso | 等静压球坯 | machine:cer_granule | 持有 cer_ball_green ×8 | cer_sin_granule ×4 |
| machine:cer_dry | 干压环坯 | machine:cer_sic、machine:cer_hood | 持有 cer_ring_green ×8 | cer_sic_powder ×4 |
| machine:cer_cast | 流延刀片坯 | machine:cer_slurry | 持有 cer_sheet_green ×8 | cer_zr_powder ×2 |
| machine:cer_burnout_fast | 快排胶 | machine:cer_burnout | 放置 cer_debind_ball_fast ×1 | cer_ball_green ×8 |
| machine:cer_burnout | 慢排胶 | machine:cer_iso | 持有 cer_ball_brown ×8 | cer_ball_green ×4 |
| machine:cer_chip | 崩边料回磨 | machine:cer_dry | 放置 cer_remill_sic ×1 | resin ×4 |
| machine:cer_offcut | 边角料回浆 | machine:cer_cast | 放置 cer_remill_zr ×1 | cer_zr_powder ×2 |
