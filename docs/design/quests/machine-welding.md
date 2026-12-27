# 电气时代：焊材与焊法（machine:welding）

共 15 个任务。本文件由任务数据生成，不要手改。

| 任务 | 标题 | 前置 | 完成条件 | 奖励 |
| --- | --- | --- | --- | --- |
| machine:weld_hall | 开焊接厂 |  | 放置 plant_terminal_welding ×1 | plate_steel ×16 |
| machine:weld_bevel | 铣厚板坡口 | machine:weld_hall | 放置 weld_bevel_mill_t4 ×1 | plate_steel ×16 |
| machine:weld_coat | 给焊条裹药皮 | machine:weld_hall | 放置 weld_coater_t4 ×1 | 黏土 ×8 |
| machine:weld_shear | 剪薄板料 | machine:weld_hall | 放置 weld_shear_t4 ×1 | plate_steel ×8 |
| machine:weld_dry | 烘干焊条 | machine:weld_coat | 交付 stick_electrode ×32 | 石灰岩 ×8 |
| machine:weld_wire | 拉焊丝 | machine:weld_hall | 交付 welding_wire ×32 | rod_steel ×8 |
| machine:weld_preheat | 坡口件先预热 | machine:weld_bevel | 放置 weld_preheat_t4 ×1 | prep_thick ×4 |
| machine:weld_cold | 先焊一批冷焊件 | machine:weld_bevel、machine:weld_dry | 放置 weld_arc_cold_t4 ×1 | stick_electrode ×16 |
| machine:weld_flux | 用焊渣配焊剂 | machine:weld_wire | 放置 weld_flux_mixer_t4 ×1 | slag ×8 |
| machine:weld_co2 | 制保护气 | machine:weld_wire | 放置 weld_co2_t4 ×1 | coke ×8 |
| machine:weld_arc | 手工电弧焊 | machine:weld_preheat、machine:weld_dry | 放置 weld_arc_t4 ×1 | stick_electrode ×16 |
| machine:weld_stub | 焊条头回炉 | machine:weld_arc | 放置 weld_stub_t4 ×1 | stick_electrode ×8 |
| machine:weld_mig | 气保焊薄板 | machine:weld_co2、machine:weld_shear | 放置 weld_mig_t4 ×1 | welding_wire ×8 |
| machine:weld_saw | 埋弧焊长直缝 | machine:weld_preheat、machine:weld_flux | 放置 weld_saw_t4 ×1 | saw_flux ×16 |
| machine:weld_anneal | 焊后热处理 | machine:weld_arc | 放置 weld_anneal_t4 ×1 | prep_hot ×4 |
