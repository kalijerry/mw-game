# 魔法与工业互通（magic:exchange）

共 51 个任务。本文件由任务数据生成，不要手改。

| 任务 | 标题 | 前置 | 完成条件 | 奖励 |
| --- | --- | --- | --- | --- |
| magic:route_steel | 绕开钢厂 | magic:infusion_t1 | 持有 ingot_steel ×12 | coke ×8 |
| magic:route_catalyst | 催化剂交货 | magic:infusion_t1 | 交付 catalyst ×8 | biomass ×8 |
| magic:route_cement | 水泥交货 | magic:infusion_t1 | 交付 cement ×24 | 石灰岩 ×16 |
| magic:route_silicon | 注谐硅晶锭 | magic:infusion_t2 | 持有 boule_silicon ×4 | 经验 20 |
| magic:cluster_iron | 铁矿三出 | magic:enrich | 持有 ore_cluster_iron ×16 | 煤块 ×16 |
| magic:route_stainless | 注谐不锈钢 | magic:route_steel | 交付 ingot_stainless ×8 | rod_bronze ×4 |
| magic:route_plastic | 注谐塑料 | magic:route_catalyst | 交付 plate_plastic ×9 | 石英 ×8 |
| magic:cluster_copper | 铜矿三出（可选） | magic:enrich | 持有 ore_cluster_copper ×16 | 经验 20 |
| magic:route_power | 谐质发电 | magic:infusion_t1 | 放置 essence_generator ×1 | 煤块 ×8 |
| magic:route_power_2 | 二级发电机 | magic:route_power | 放置 essence_generator_t2 ×1 | resonance_crystal ×1 |
| magic:lab_bench | 共享工位 | magic:lab_guide | 放置 essence_workbench ×1 | 植物纤维 ×4 |
| magic:lab_charge | 四批试料 | magic:lab_bench | 交付 harmony_dust ×4；交付 essence_vial ×4 | 玻璃 ×4 |
| magic:lab_cell | 短班储料 | magic:lab_charge | 合成 essence_cell_t1 ×1 | 石英 ×4 |
| magic:lab_bulk | 两种班次 | magic:lab_cell | 合成 essence_cell_t3 ×1；持有 essence_cell_t2 ×1 | 煤块 ×4 |
| magic:lab_valve | 中途截流 | magic:lab_bench | 合成 essence_valve ×1 | 木板 ×4 |
| magic:lab_compare | 限制超前量 | magic:lab_valve | 合成 essence_comparator ×1 | 植物纤维 ×4 |
| magic:lab_demand | 按单补料 | magic:lab_compare | 合成 essence_demand_link ×1 | 玻璃 ×4 |
| magic:lab_arm | 定时取料 | magic:lab_charge | 合成 timed_arm ×1 | 石英 ×4 |
| magic:lab_parallel | 分设出料与回料台 | magic:lab_arm、magic:lab_demand | 放置 essence_workbench ×2；持有 timed_arm ×1；持有 essence_demand_link ×1 | 煤块 ×4 |
| magic:lab_tower | 晶体起步 | magic:lab_bench | 合成 essence_tower ×1；持有 石英 ×1 | 木板 ×4 |
| magic:lab_mixer | 锡线模具 | magic:lab_bench | 合成 essence_mixer ×1；持有 ingot_tin ×1 | 植物纤维 ×4 |
| magic:lab_pattern | 锡线回刻 | magic:lab_mixer | 合成 replicate_template ×1；持有 wire_tin ×1 | 玻璃 ×4 |
| magic:lab_nickel | 中继绕线 | magic:lab_bench | 合成 relay_reader ×1；持有 ingot_nickel ×1 | 石英 ×4 |
| magic:lab_label | 绕线标罐 | magic:lab_nickel | 合成 relay_binder ×1；持有 wire_nickel ×1 | 煤块 ×4 |
| magic:lab_foil | 终端压箔 | magic:lab_nickel | 合成 essence_terminal_portable ×1；持有 plate_aluminum ×1 | 木板 ×4 |
| magic:lab_scan | 扫描铝箔 | magic:lab_foil | 合成 harmony_scanner ×1；持有 foil_aluminum ×1 | 植物纤维 ×4 |
| magic:lab_wash | 恒流洗片 | magic:lab_foil | 合成 constant_water_tank ×1；持有 wafer_blank ×1 | 玻璃 ×4 |
| magic:lab_wafer | 净片分装 | magic:lab_wash | 交付 wafer_clean ×1；交付 essence_tank_label ×1 | 石英 ×4 |
| magic:lab_bronze | 共享箱定齿 | magic:lab_bench | 合成 freq_vault_harmony ×1；持有 ingot_bronze ×1 | 煤块 ×4 |
| magic:lab_card | 齿轮压卡 | magic:lab_bronze | 持有 research_log ×1；持有 gear_bronze ×1 | 木板 ×4 |
| magic:lab_steel | 补录钢齿形 | magic:lab_card | 持有 sample_supplement ×1；持有 ingot_steel ×1 | 植物纤维 ×4 |
| magic:lab_cap | 钢制基座 | magic:lab_steel | 持有 arm_action_card ×1；持有 gear_steel ×1 | 玻璃 ×4 |
| magic:lab_aluminum | 轻型齿轮 | magic:lab_cap | 持有 node_cap ×1；持有 ingot_aluminum ×1 | 石英 ×4 |
| magic:lab_grate | 回收成滤格 | magic:lab_aluminum、magic:lab_label | 持有 essence_tank_label ×1；持有 gear_aluminum ×1 | 煤块 ×4 |
| magic:lab_catalyst | 样板催化 | magic:lab_pattern | 持有 essence_extract_pattern ×1；持有 plate_aluminum ×1 | 木板 ×4 |
| magic:lab_herb | 催化供奉物 | magic:lab_catalyst、magic:lab_grate | 持有 feed_grate_filter ×1；持有 catalyst ×1 | 植物纤维 ×4 |
| magic:lab_brass | 黄铜拉杆 | magic:lab_tower | 合成 node_core ×1；持有 ingot_brass ×1 | 玻璃 ×4 |
| magic:lab_crystal | 过滤结晶 | magic:lab_brass | 合成 essence_filter ×1；持有 rod_brass ×1 | 石英 ×4 |
| magic:lab_plate | 样本压黄铜 | magic:lab_scan | 持有 research_sample ×1；持有 plate_brass ×1 | 煤块 ×4 |
| magic:lab_ritual | 切换供奉工序 | magic:lab_plate、magic:lab_tower | 持有 essence_tower ×1；持有 gear_brass ×1 | 木板 ×4 |
| magic:lab_binder | 钢板装订 | magic:lab_bench | 持有 harmony_guide ×1；持有 plate_steel ×1 | 植物纤维 ×4 |
| magic:lab_bio | 生物质供奉 | magic:lab_binder | 合成 relay_port ×1；持有 biomass ×1 | 玻璃 ×4 |
| magic:lab_growth | 祭台交班 | magic:lab_bio、magic:lab_herb | 交付 herb_bundle ×3；交付 relay_port ×1 | 石英 ×4 |
| magic:lab_wire | 双线交货 | magic:lab_pattern、magic:lab_label | 交付 wire_tin ×2；交付 wire_nickel ×2 | 煤块 ×4 |
| magic:lab_archive | 自动取样套件 | magic:lab_scan、magic:lab_card | 交付 research_sample ×1；交付 arm_action_card ×1 | 木板 ×4 |
| magic:lab_pair | 两条注谐支线 | magic:lab_crystal、magic:lab_catalyst | 交付 resonance_crystal ×1；交付 catalyst ×1 | 植物纤维 ×4 |
| magic:lab_spare | 十六批备用台 | magic:lab_parallel、magic:lab_bulk | 交付 essence_cell_t2 ×1；交付 essence_valve ×1 | 玻璃 ×4 |
| magic:lab_restart | 快线防空转 | magic:lab_compare、magic:lab_arm | 交付 essence_comparator ×1；交付 timed_arm ×1 | 石英 ×4 |
| magic:lab_repair | 替换易损件 | magic:lab_grate、magic:lab_card | 交付 feed_grate_filter ×1；交付 arm_action_card ×1 | 煤块 ×4 |
| magic:lab_transfer | 三路供奉备料 | magic:lab_ritual、magic:lab_bio | 交付 gear_brass ×1；交付 biomass ×1；交付 catalyst ×1 | 木板 ×4 |
| magic:lab_commission | 整班交付 | magic:lab_spare、magic:lab_restart、magic:lab_transfer | 交付 essence_demand_link ×1；交付 essence_cell_t3 ×1；交付 harmony_dust ×32；交付 essence_vial ×32 | 植物纤维 ×4 |
