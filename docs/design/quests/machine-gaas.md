# 砷化镓与射频（machine:gaas）

共 10 个任务。本文件由任务数据生成，不要手改。

| 任务 | 标题 | 前置 | 完成条件 | 奖励 |
| --- | --- | --- | --- | --- |
| machine:gaas_leacher | 烟灰里有砷 |  | 放置 soot_leacher ×1 | soot ×8 |
| machine:gaas_oxide | 提一批氧化砷 | machine:gaas_leacher | 持有 arsenic_oxide ×8 | soot ×8 |
| machine:gaas_fixer | 废液单独处理 | machine:gaas_leacher | 放置 arsenic_fixer ×1 | 熟石灰 ×16 |
| machine:gaas_puller | 拉单晶 | machine:gaas_oxide | 持有 gaas_ingot ×4 | powder_gallium ×4 |
| machine:gaas_cake | 固化成渣 | machine:gaas_fixer | 交付 arsenic_cake ×4 | 熟石灰 ×8 |
| machine:gaas_saw | 切晶片 | machine:gaas_puller | 持有 gaas_wafer ×8 | powder_gallium ×2 |
| machine:gaas_offcuts | 边角回收镓 | machine:gaas_saw | 交付 gaas_offcut ×8 | lye ×4 |
| machine:gaas_epi_layer | 外延层 | machine:gaas_saw | 持有 gaas_epi ×4 | powder_gallium ×2 |
| machine:gaas_die | 射频管芯 | machine:gaas_epi_layer | 持有 rf_die ×16 | ingot_silver ×2 |
| machine:gaas_module | 射频模块 | machine:gaas_die | 持有 rf_module ×4 | wire ×8 |
