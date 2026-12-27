# 区域电网器材（machine:electric_gridworks）

共 16 个任务。本文件由任务数据生成，不要手改。

| 任务 | 标题 | 前置 | 完成条件 | 奖励 |
| --- | --- | --- | --- | --- |
| machine:grid_works | 开电网器材厂 |  | 放置 plant_terminal_gridworks ×1 | wire ×16 |
| machine:grid_oil | 精制变压器油 | machine:grid_works | 放置 xfmr_oil_purifier_t4 ×1 | 黏土 ×16 |
| machine:grid_body | 磨瓷泥、压湿坯 | machine:grid_works | 放置 porcelain_press_t4 ×1；交付 porcelain_green ×16 | 黏土 ×16 |
| machine:grid_tank | 焊油箱 | machine:grid_works | 放置 xfmr_tank_welder_t4 ×1；交付 transformer_tank ×4 | plate_steel ×16 |
| machine:grid_dry | 干燥上釉 | machine:grid_body | 放置 porcelain_glazer_t4 ×1；交付 porcelain_glazed ×16 | 灰釉 ×4 |
| machine:grid_stack | 叠器身 | machine:grid_tank | 放置 xfmr_stacker_t4 ×1；交付 transformer_active_wet ×4 | winding_copper ×8 |
| machine:grid_fire | 烧一窑 | machine:grid_dry | 放置 porcelain_kiln_t4 ×1；交付 porcelain_fired ×16 | 煤块 ×8 |
| machine:grid_vacdry | 真空干燥 | machine:grid_stack | 放置 xfmr_dryer_t4 ×1；交付 transformer_active ×4 | transformer_core ×2 |
| machine:grid_hipot | 过耐压 | machine:grid_fire | 放置 hipot_bench_t4 ×1；交付 insulator ×15 | plate_steel ×8 |
| machine:grid_scrap | 碎瓷回炉 | machine:grid_hipot | 放置 porcelain_crusher_t4 ×1；交付 porcelain_scrap ×4 | 黏土 ×8 |
| machine:grid_fill | 真空注油 | machine:grid_vacdry、machine:grid_oil、machine:grid_bushing | 放置 xfmr_filler_t4 ×1；交付 transformer_filled ×4 | bushing_hv ×4 |
| machine:grid_string | 胶装户外串 | machine:grid_hipot | 交付 insulator_hv ×4 | rod_steel ×8 |
| machine:grid_refilter | 脏油回炼 | machine:grid_fill | 放置 xfmr_oil_filter_t4 ×1 | 黏土 ×16 |
| machine:grid_bushing | 装瓷套管 | machine:grid_string | 交付 bushing_hv ×4 | wire ×16 |
| machine:grid_xtest | 试验芯体 | machine:grid_fill | 放置 xfmr_test_bench_t4 ×1；交付 transformer_unit ×4 | plate_aluminum ×16 |
| machine:grid_t4 | 装四档变压器 | machine:grid_xtest | 交付 transformer_t4 ×1 | wire ×32 |
