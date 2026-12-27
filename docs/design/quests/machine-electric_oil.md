# 电气时代：石油主线（machine:electric_oil）

共 8 个任务。本文件由任务数据生成，不要手改。

| 任务 | 标题 | 前置 | 完成条件 | 奖励 |
| --- | --- | --- | --- | --- |
| machine:desalt | 原油脱盐 |  | 机器产出 desalted_crude 8000 毫升 | iron_plate ×16 |
| machine:cuts | 分出馏分 | machine:desalt | 机器产出 heavy_oil 8000 毫升 | cable_t4 ×2 |
| machine:desulfur | 轻油脱硫 | machine:cuts | 机器产出 diesel 8000 毫升 | powder_coal ×16 |
| machine:diesel_power | 柴油发电 | machine:desulfur | 放置 gas_generator_t2 ×2 | cable_t4 ×4 |
| machine:grease | 润滑脂 | machine:cuts | 机器产出 lubricating_grease ×32 | 黏土 ×16 |
| machine:recovered_sulfur | 硫磺回收 | machine:desulfur | 持有 powder_sulfur ×32 | carbon_black ×8 |
| machine:diesel_scale | 成规模出油（可选） | machine:desulfur | 机器产出 diesel 64000 毫升 | plate_stainless ×16 |
| machine:grease_stock | 润滑脂备货（可选） | machine:grease | 交付 lubricating_grease ×64 | drive_t3 ×1 |
