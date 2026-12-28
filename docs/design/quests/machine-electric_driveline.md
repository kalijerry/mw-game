# 传动总装（machine:electric_driveline）

共 7 个任务。本文件由任务数据生成，不要手改。

| 任务 | 标题 | 前置 | 完成条件 | 奖励 |
| --- | --- | --- | --- | --- |
| machine:driveline_works | 开传动总装厂 |  | 放置 plant_terminal_driveline ×1 | plate_steel ×16 |
| machine:driveline_heat | 连续加热和调质 | machine:driveline_works | 放置 dl_billet_furnace_t4 ×1；放置 dl_temper_line_t4 ×1 | coke ×16 |
| machine:driveline_forge | 模锻压力线 | machine:driveline_heat | 放置 dl_forge_press_t4 ×1 | forging_die ×1 |
| machine:driveline_gear | 齿轮加工中心 | machine:driveline_forge | 放置 dl_gear_center_t4 ×1 | coke ×8 |
| machine:driveline_box | 减速箱装配岛 | machine:driveline_gear | 放置 dl_box_cell_t4 ×1 | ball_bearing ×8 |
| machine:driveline_drive | 驱动件总装线 | machine:driveline_box | 放置 dl_drive_line_t4 ×1；交付 drive_t4 ×4 | lubricating_grease ×8 |
| machine:driveline_run_in | 成排跑合 | machine:driveline_drive | 放置 dl_run_in_t4 ×1；交付 drive_t5_prime ×7 | lubricating_grease ×8 |
