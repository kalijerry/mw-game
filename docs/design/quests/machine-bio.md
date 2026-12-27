# 生物制造与神经处理器（machine:bio）

共 31 个任务。本文件由任务数据生成，不要手改。

| 任务 | 标题 | 前置 | 完成条件 | 奖励 |
| --- | --- | --- | --- | --- |
| machine:bio_terminal | 立一座生物制造厂 |  | 放置 plant_terminal_bio ×1 | plate_titanium ×16 |
| machine:bio_medium | 不靠农牧的培养基 | machine:bio_terminal | 机器产出 nutrient 8000 毫升 | 原木 ×16 |
| machine:bio_sterilizer | 灭菌再接种 | machine:bio_medium | 放置 bio_sterilizer ×1 | plate_titanium ×8 |
| machine:bio_seed | 扩培第一批菌株 | machine:bio_sterilizer | 放置 bio_seed_tank ×1 | glass_fiber ×4 |
| machine:bio_strain | 菌株备货 | machine:bio_seed | 持有 industrial_strain ×8 | salt ×8 |
| machine:bio_fermenter | 连续发酵罐 | machine:bio_seed | 放置 bio_fermenter ×1 | 信号线 ×8 |
| machine:bio_batch_lactic | 分批换产：乳酸 | machine:bio_strain | 机器产出 lactic_broth 4000 毫升 | 原木 ×16 |
| machine:bio_biogas | 废液变沼气 | machine:bio_centrifuge | 机器产出 biogas 4000 毫升 | firebrick ×8 |
| machine:bio_centrifuge | 离心分出粗酶 | machine:bio_fermenter | 放置 bio_centrifuge ×1 | plate_titanium ×8 |
| machine:bio_plastic | 生物塑料粒 | machine:bio_batch_lactic | 机器产出 bioplastic_resin ×32 | glass_fiber ×8 |
| machine:bio_cells | 失活细胞堆肥 | machine:bio_centrifuge | 持有 fertilizer ×16 | 原木 ×8 |
| machine:bio_column | 层析提纯 | machine:bio_centrifuge | 放置 bio_chromatograph ×1 | salt ×8 |
| machine:bio_plastic_use | 塑料板交货 | machine:bio_plastic | 交付 plate_plastic ×32 | iron_plate ×16 |
| machine:bio_salt | 废液回收盐 | machine:bio_column | 机器产出 salt ×16 | plate_titanium ×4 |
| machine:bio_enzyme | 第一批酶制剂 | machine:bio_column | 持有 enzyme_prep ×8 | glass_fiber ×4 |
| machine:bio_lowtemp | 酶法低温合成 | machine:bio_enzyme | 机器产出 bisphenol 10800 毫升 | glass_fiber ×8 |
| machine:bio_scaffold | 凝胶支架 | machine:bio_enzyme | 持有 gel_scaffold ×16 | industrial_strain ×4 |
| machine:bio_seeder | 支架接种 | machine:bio_scaffold | 放置 bio_seeder ×1 | gel_scaffold ×8 |
| machine:bio_perfusion | 灌流培养 | machine:bio_seeder | 放置 bio_perfusion ×4 | plate_titanium ×8 |
| machine:bio_inspect | 成熟检测 | machine:bio_perfusion | 放置 bio_inspector ×1 | 信号线 ×8 |
| machine:bio_tissue | 成熟组织 | machine:bio_inspect | 持有 mature_tissue ×16 | wire_platinum ×4 |
| machine:bio_electrode | 电极阵列 | machine:bio_inspect | 持有 electrode_array ×8 | polyimide_film ×2 |
| machine:bio_bond | 接合成神经组织 | machine:bio_tissue、machine:bio_electrode | 放置 bio_bonder ×1 | plate_titanium ×8 |
| machine:bio_predict | 改训预测维护 | machine:bio_bond | 持有 processor_predict ×1 | 信号线 ×16 |
| machine:bio_train | 训练成排产 | machine:bio_bond | 持有 processor_schedule ×4 | server_node ×1 |
| machine:bio_vision | 改训图像检测 | machine:bio_bond | 持有 processor_vision ×1 | laser_source ×2 |
| machine:bio_predict_rack | 让服务器多活一倍 | machine:bio_predict | 放置 dc_rack_predictive ×2 | server_node ×2 |
| machine:bio_rack | 第一架神经机架 | machine:bio_train | 放置 dc_rack_neural ×1 | cable_t6 ×8 |
| machine:bio_dispatch | 省电路的调度控制器 | machine:bio_train | 持有 dispatch_controller ×1 | control_cable ×16 |
| machine:bio_tester | 神经视觉检测台 | machine:bio_vision | 放置 pcb_tester_neural ×1 | ic_g2 ×16 |
| machine:bio_loop | 八架分两组 | machine:bio_rack | 放置 dc_rack_neural ×8 | processor_schedule ×2 |
