# 区域电网器材（machine:electric_gridworks）

共 35 个任务。本文件由任务数据生成，不要手改。

| 任务 | 标题 | 前置 | 完成条件 | 奖励 |
| --- | --- | --- | --- | --- |
| machine:grid_works | 开电网器材厂 |  | 放置 plant_terminal_gridworks ×1 | wire ×16 |
| machine:grid_oil | 精制变压器油 | machine:grid_works | 放置 xfmr_oil_purifier_t4 ×1 | 黏土 ×16 |
| machine:sw_works | 开开关与铁塔车间 | machine:grid_works | 放置 plant_terminal_switchyard ×1 | plate_steel ×16 |
| machine:grid_body | 磨瓷泥、压湿坯 | machine:grid_works | 放置 porcelain_press_t4 ×1；交付 porcelain_green ×16 | 黏土 ×16 |
| machine:grid_tank | 焊油箱 | machine:grid_works | 放置 xfmr_tank_welder_t4 ×1；交付 transformer_tank ×4 | plate_steel ×16 |
| machine:sw_mill | 轧角钢 | machine:sw_works | 放置 angle_mill_t4 ×1；交付 angle_blank ×16 | plate_steel ×16 |
| machine:sw_breaker | 装断路器 | machine:sw_works、machine:grid_hipot | 放置 breaker_bench_t4 ×1；交付 circuit_breaker ×4 | insulator ×8 |
| machine:grid_dry | 干燥上釉 | machine:grid_body | 放置 porcelain_glazer_t4 ×1；交付 porcelain_glazed ×16 | 灰釉 ×4 |
| machine:grid_stack | 叠器身 | machine:grid_tank | 放置 xfmr_stacker_t4 ×1；交付 transformer_active_wet ×4 | winding_copper ×8 |
| machine:sw_punch | 冲孔 | machine:sw_mill | 放置 angle_punch_t4 ×1；交付 angle_punched ×16 | rod_steel ×16 |
| machine:sw_instr | 绕互感器 | machine:sw_breaker | 放置 instr_winder_t4 ×1；交付 instrument_xfmr ×4 | winding_copper ×4 |
| machine:grid_fire | 烧一窑 | machine:grid_dry | 放置 porcelain_kiln_t4 ×1；交付 porcelain_fired ×16 | 煤块 ×8 |
| machine:grid_vacdry | 真空干燥 | machine:grid_stack | 放置 xfmr_dryer_t4 ×1；交付 transformer_active ×4 | transformer_core ×2 |
| machine:sw_pickle | 酸洗 | machine:sw_punch | 放置 angle_pickler_t4 ×1；交付 angle_pickled ×16 | 煤块 ×16 |
| machine:sw_offcut | 角料回炉 | machine:sw_punch | 交付 punch_offcut ×8 | plate_steel ×4 |
| machine:sw_relay | 装保护继电器 | machine:sw_breaker | 放置 relay_bench_t4 ×1；交付 protect_relay ×4 | wire ×32 |
| machine:grid_hipot | 过耐压 | machine:grid_fire | 放置 hipot_bench_t4 ×1；交付 insulator ×15 | plate_steel ×8 |
| machine:grid_scrap | 碎瓷回炉 | machine:grid_hipot | 放置 porcelain_crusher_t4 ×1；交付 porcelain_scrap ×4 | 黏土 ×8 |
| machine:grid_fill | 真空注油 | machine:grid_vacdry、machine:grid_oil、machine:grid_bushing | 放置 xfmr_filler_t4 ×1；交付 transformer_filled ×4 | bushing_hv ×4 |
| machine:sw_zinc | 热镀锌 | machine:sw_pickle | 放置 galvanize_bath_t4 ×1；交付 steel_galvanized ×32 | ingot_zinc ×8 |
| machine:sw_cabinet | 合装与合闸试验 | machine:sw_instr、machine:sw_relay | 放置 cabinet_bench_t4 ×1；放置 cabinet_test_t4 ×1；交付 switch_cabinet ×7 | copper_busbar ×16 |
| machine:grid_string | 胶装户外串 | machine:grid_hipot | 交付 insulator_hv ×4 | rod_steel ×8 |
| machine:grid_refilter | 脏油回炼 | machine:grid_fill | 放置 xfmr_oil_filter_t4 ×1 | 黏土 ×16 |
| machine:sw_straight | 拼直线塔件 | machine:sw_zinc、machine:grid_string | 交付 tower_kit_straight ×2 | rod_steel ×16 |
| machine:sw_rewire | 返工接错的柜子 | machine:sw_cabinet | 交付 switch_cabinet_miswired ×1 | wire ×16 |
| machine:grid_bushing | 装瓷套管 | machine:grid_string | 交付 bushing_hv ×4 | wire ×16 |
| machine:grid_xtest | 试验芯体 | machine:grid_fill | 放置 xfmr_test_bench_t4 ×1；交付 transformer_unit ×4 | plate_aluminum ×16 |
| machine:sw_corner | 拼转角塔件 | machine:sw_straight | 交付 tower_kit_corner ×1 | forging_steel ×4 |
| machine:grid_t4 | 装四档变压器 | machine:grid_xtest | 交付 transformer_t4 ×1 | wire ×32 |
| machine:sw_terminal | 拼终端塔件 | machine:sw_corner、machine:grid_bushing | 交付 tower_kit_terminal ×2 | forging_steel ×4 |
| machine:line_bay | 摆一个出线间隔 | machine:sw_cabinet、machine:grid_t4 | 放置 line_bay_t4 ×1；放置 bay_switch_t4 ×1；放置 bay_transformer_t4 ×1 | cable_t4 ×16 |
| machine:line_towers | 立第一回线 | machine:line_bay、machine:sw_terminal | 放置 line_tower_terminal_t4 ×1；放置 line_tower_straight_t4 ×1 | wire ×32 |
| machine:line_corner | 绕开地形 | machine:line_towers | 放置 line_tower_corner_t4 ×1 | plate_steel ×16 |
| machine:line_live | 对面间隔投运 | machine:line_towers | 放置 line_bay_t4 ×2 | insulator ×16 |
| machine:line_ring | 建第二回 | machine:line_live | 放置 line_bay_t4 ×4；放置 line_tower_terminal_t4 ×4 | cable_t4 ×32 |
