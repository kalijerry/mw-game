# 蚀与净化（magic:decay）

共 28 个任务。本文件由任务数据生成，不要手改。

| 任务 | 标题 | 前置 | 完成条件 | 奖励 |
| --- | --- | --- | --- | --- |
| magic:decay_bed_root | 培育母木 |  | 合成 harmony_wood_log ×1 | 草块 ×4 |
| magic:decay_bed_bed | 四格苗床 | magic:decay_bed_root | 放置 harmony_wood_log ×1 | 木板 ×3 |
| magic:decay_bed_tree | 在母木上育林 | magic:decay_bed_bed | 合成 harmony_wood_sapling ×1 | 植物纤维 ×3 |
| magic:decay_bed_compost | 堆制底肥 | magic:decay_bed_bed | 合成 organic_waste ×4 | 石英 ×2 |
| magic:decay_bed_wash | 蒸取洗液 | magic:decay_bed_bed | 持有 herb_extract ×1；持有 植物纤维 ×2 | 玻璃 ×2 |
| magic:decay_bed_boards | 锯制隔板 | magic:decay_bed_tree | 合成 harmony_wood_planks ×4 | 草块 ×4 |
| magic:decay_bed_fert | 缩短育苗时间 | magic:decay_bed_compost、magic:decay_bed_tree | 合成 harmony_fertilizer ×1 | 植物纤维 ×4 |
| magic:decay_bed_cloth | 浸制抹净布 | magic:decay_bed_wash | 合成 cleansing_cloth ×1 | 石英 ×2 |
| magic:decay_bed_pair | 给玻璃作坊备料 | magic:decay_bed_fert | 持有 crop_seed_rigid ×1；持有 crop_seed_flow ×1 | 草块 ×4 |
| magic:decay_bed_risk | 围住第一处蚀源 | magic:decay_bed_boards、magic:decay_bed_cloth | 合成 crop_seed_decay ×1；持有 harmony_wood_planks ×1 | 玻璃 ×2 |
| magic:decay_bed_glass | 一炉玻璃一对晶 | magic:decay_bed_pair | 交付 玻璃 ×4；交付 石英 ×2 | 植物纤维 ×4 |
| magic:decay_bed_fuel | 留种供热 | magic:decay_bed_pair | 合成 crop_seed_blaze ×1；持有 煤块 ×1 | 玻璃 ×2 |
| magic:decay_bed_paste | 从染蚀格回收 | magic:decay_bed_risk | 持有 repair_paste_infused ×1 | 植物纤维 ×4 |
| magic:decay_bed_buffer | 用废料洗隔间 | magic:decay_bed_risk、magic:decay_bed_compost | 持有 organic_waste ×2；持有 crop_seed_decay ×1 | 草块 ×3 |
| magic:decay_bed_steel | 钢锭两侧配晶 | magic:decay_bed_glass、magic:decay_bed_fuel | 持有 resonance_crystal ×2；持有 ingot_steel ×1 | 植物纤维 ×4 |
| magic:decay_bed_restart | 停长后的复种包 | magic:decay_bed_paste | 持有 repair_paste_infused ×1；持有 cleansing_cloth ×1；持有 harmony_fertilizer ×1 | 草块 ×4 |
| magic:decay_bed_rotation | 四格轮种 | magic:decay_bed_fuel、magic:decay_bed_buffer | 持有 crop_seed_rigid ×1；持有 crop_seed_flow ×1；持有 crop_seed_blaze ×1；持有 crop_seed_decay ×1 | 石英 ×3 |
| magic:decay_bed_hatchet | 给育林场配斧 | magic:decay_bed_steel、magic:decay_bed_tree | 持有 infused_axe_t2 ×1 | rod_bronze ×2 |
| magic:decay_bed_alloy | 四对副材 | magic:decay_bed_steel、magic:decay_bed_rotation | 持有 硫磺 ×2；持有 coke ×2；持有 ingot_titanium ×2；持有 resonance_crystal ×2 | 玻璃 ×4 |
| magic:decay_bed_ore | 蚀钢炉前供料（可选） | magic:decay_bed_alloy | 交付 硫磺 ×8；交付 coke ×8 | 植物纤维 ×8 |
| magic:decay_bed_barrier | 分建净区 | magic:decay_bed_boards、magic:decay_bed_restart | 放置 harmony_wood_planks ×4；放置 harmony_wood_log ×1 | 石英 ×4 |
| magic:decay_bed_stock | 整床催熟供货（可选） | magic:decay_bed_rotation | 交付 harmony_fertilizer ×20 | 植物纤维 ×8 |
| magic:decay_bed_farm | 整地与开垦 | magic:decay_bed_hatchet、magic:decay_bed_compost | 持有 infused_hoe_t2 ×1；持有 infused_shovel_t2 ×1 | 植物纤维 ×4 |
| magic:decay_bed_kit | 蚀区伐木包 | magic:decay_bed_alloy、magic:decay_bed_hatchet | 持有 decay_steel_axe_t4 ×1；持有 cleansing_cloth ×2 | 石英 ×4 |
| magic:decay_bed_rescue | 双侧抢修 | magic:decay_bed_restart、magic:decay_bed_barrier | 交付 repair_paste_infused ×2；交付 cleansing_cloth ×2 | 玻璃 ×4 |
| magic:decay_bed_supply | 移交封闭苗圃 | magic:decay_bed_barrier | 交付 harmony_wood_sapling ×4；交付 harmony_wood_planks ×4 | 草块 ×8 |
| magic:decay_bed_forest | 林场周转 | magic:decay_bed_supply、magic:decay_bed_farm | 交付 harmony_wood_log ×12 | 石英 ×6 |
| magic:decay_bed_depot | 两场独立运行 | magic:decay_bed_kit、magic:decay_bed_rescue、magic:decay_bed_supply | 放置 harmony_wood_log ×2；持有 decay_steel_shovel_t4 ×1；持有 repair_paste_infused ×2 | 植物纤维 ×8 |
