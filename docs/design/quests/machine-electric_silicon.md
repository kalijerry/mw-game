# 电气时代：硅钢与铁芯（machine:electric_silicon）

共 16 个任务。本文件由任务数据生成，不要手改。

| 任务 | 标题 | 前置 | 完成条件 | 奖励 |
| --- | --- | --- | --- | --- |
| machine:ferrosilicon | 配硅铁 |  | 持有 ferrosilicon ×16 | 石英 ×16 |
| machine:silicon_ingot | 浇硅钢锭 | machine:ferrosilicon | 机器产出 ingot_silicon_steel ×16 | coke ×8 |
| machine:silicon_hot_roll | 热轧成带 | machine:silicon_ingot | 持有 silicon_steel_hot ×16 | iron_plate ×4 |
| machine:silicon_thick | 冷轧厚片 | machine:silicon_hot_roll | 持有 silicon_sheet_thick ×32 | plate_brass ×4 |
| machine:silicon_thin | 冷轧薄片 | machine:silicon_hot_roll | 持有 silicon_sheet_thin ×32 | gear_brass ×4 |
| machine:annealer | 砌退火炉 | machine:silicon_thick | 放置 annealing_furnace ×1 | brick ×16 |
| machine:anneal_motor | 氮气退火 | machine:annealer | 机器产出 silicon_sheet_motor ×32 | cable_t3 ×2 |
| machine:anneal_thin | 薄片退火 | machine:annealer、machine:silicon_thin | 机器产出 silicon_sheet_motor_thin ×32 | plate_aluminum ×4 |
| machine:anneal_oriented | 氢气退火取向 | machine:annealer、machine:silicon_thin | 机器产出 silicon_sheet_oriented ×16 | plate_steel ×4 |
| machine:punch | 装冲片机 | machine:anneal_motor | 放置 lamination_punch ×1 | rod_steel ×8 |
| machine:silicon_scrap | 边角回炉 | machine:punch | 交付 silicon_scrap ×16 | ingot_silicon_steel ×2 |
| machine:laminations | 冲出电机片 | machine:punch | 机器产出 stator_lamination ×32 | iron_plate ×4 |
| machine:motor_core | 叠装压紧 | machine:laminations | 持有 motor_core ×4 | rod_steel ×4 |
| machine:motor_core_thin | 低损耗铁芯 | machine:motor_core、machine:anneal_thin | 持有 motor_core_thin ×2 | cable_t3 ×2 |
| machine:transformer_core | 变压器铁芯 | machine:anneal_oriented | 持有 transformer_core ×2 | iron_plate ×4 |
| machine:transformer_wound | 绕一台变压器 | machine:transformer_core、machine:winding_copper | 放置 transformer_t5 ×1 | cable_t4 ×4 |
