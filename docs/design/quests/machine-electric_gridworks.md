# 区域电网器材（machine:electric_gridworks）

共 8 个任务。本文件由任务数据生成，不要手改。

| 任务 | 标题 | 前置 | 完成条件 | 奖励 |
| --- | --- | --- | --- | --- |
| machine:grid_works | 开电网器材厂 |  | 放置 plant_terminal_gridworks ×1 | wire ×16 |
| machine:grid_body | 磨瓷泥、压湿坯 | machine:grid_works | 放置 porcelain_press_t4 ×1；交付 porcelain_green ×16 | 黏土 ×16 |
| machine:grid_dry | 干燥上釉 | machine:grid_body | 放置 porcelain_glazer_t4 ×1；交付 porcelain_glazed ×16 | 灰釉 ×4 |
| machine:grid_fire | 烧一窑 | machine:grid_dry | 放置 porcelain_kiln_t4 ×1；交付 porcelain_fired ×16 | 煤块 ×8 |
| machine:grid_hipot | 过耐压 | machine:grid_fire | 放置 hipot_bench_t4 ×1；交付 insulator ×15 | plate_steel ×8 |
| machine:grid_scrap | 碎瓷回炉 | machine:grid_hipot | 放置 porcelain_crusher_t4 ×1；交付 porcelain_scrap ×4 | 黏土 ×8 |
| machine:grid_string | 胶装户外串 | machine:grid_hipot | 交付 insulator_outdoor ×4 | rod_steel ×8 |
| machine:grid_bushing | 装瓷套管 | machine:grid_string | 交付 porcelain_bushing ×4 | wire ×16 |
