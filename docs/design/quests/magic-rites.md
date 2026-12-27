# 仪式与法阵（magic:rites）

共 39 个任务。本文件由任务数据生成，不要手改。

| 任务 | 标题 | 前置 | 完成条件 | 奖励 |
| --- | --- | --- | --- | --- |
| magic:circle_altar | 环境祭台 |  | 放置 ritual_altar ×1 | 岩石 ×6 |
| magic:circle_marks | 刻出弧线 | magic:circle_altar | 合成 ritual_circle_mark ×16 | rod_bronze ×2 |
| magic:circle_herbs | 捆扎供品 | magic:circle_altar | 合成 herb_bundle ×3 | 植物纤维 ×3 |
| magic:circle_plan | 法阵规划杖 | magic:circle_marks | 合成 ritual_planner ×1 | 石英 ×2 |
| magic:circle_ring | 围出内圈 | magic:circle_marks | 放置 ritual_circle_mark ×16 | 草块 ×4 |
| magic:circle_fuse | 点火前的准备 | magic:circle_herbs、magic:circle_marks | 合成 ritual_trigger ×1 | 木板 ×2 |
| magic:circle_pattern | 注谐样板 | magic:circle_plan | 合成 infusion_pattern ×1 | rod_bronze ×2 |
| magic:circle_wet | 润泽田垄 | magic:circle_ring、magic:circle_herbs | magic:rite_wet ×1 | 植物纤维 ×2 |
| magic:circle_calm | 守住夜间工地 | magic:circle_ring、magic:circle_herbs | magic:rite_calm ×1 | 石英 ×2 |
| magic:circle_stone | 开槽嵌阵石 | magic:circle_plan、magic:circle_ring | 挖掘 ritual_circle_mark ×1；放置 ritual_circle_r3 ×1 | plate_bronze ×2 |
| magic:circle_frames | 一板双框 | magic:circle_pattern | 持有 infusion_frame_t1 ×2 | gear_brass ×1 |
| magic:circle_fallback | 荒地冷启动 | magic:circle_pattern | 合成 stable_core ×1；持有 stabilizer_brick ×1 | 玻璃 ×2 |
| magic:circle_grow | 催长一阶 | magic:circle_wet | magic:rite_grow ×1 | 草块 ×4 |
| magic:circle_mid | 把工坊圈进来 | magic:circle_plan、magic:circle_calm | 放置 ritual_circle_r5 ×1；放置 ritual_circle_mark ×27 | 植物纤维 ×4 |
| magic:circle_stands | 隔心对供 | magic:circle_stone、magic:circle_fuse | 放置 ritual_offering_stand ×2 | 植物纤维 ×4 |
| magic:circle_reserve | 外勤仪式包（可选） | magic:circle_fuse | 交付 ritual_trigger ×4；交付 herb_bundle ×12 | 植物纤维 ×8 |
| magic:circle_refill | 原罐补谐 | magic:circle_mid | magic:rite_refill ×1 | 玻璃 ×3 |
| magic:circle_tempo | 赶工窗口 | magic:circle_mid | magic:rite_tempo ×1 | gear_brass ×1 |
| magic:circle_core | 召来稳频元件 | magic:circle_stands | 持有 stable_core ×1 | 玻璃 ×2 |
| magic:circle_outer | 外圈覆田 | magic:circle_mid、magic:circle_grow | 放置 ritual_circle_r7 ×1；放置 ritual_circle_mark ×39 | 草块 ×6 |
| magic:circle_shop | 两线同时开工 | magic:circle_tempo、magic:circle_refill | magic:rite_refill ×1；magic:rite_tempo ×1 | iron_plate ×2 |
| magic:circle_meter | 预读产量 | magic:circle_core | 放置 instability_indicator ×1 | plate_brass ×2 |
| magic:circle_vent | 断阵保护 | magic:circle_core | 放置 free_essence_vent ×1 | iron_plate ×2 |
| magic:circle_press | 压制稳谐砖 | magic:circle_core | 放置 stability_press ×1 | rod_bronze ×2 |
| magic:circle_brace | 锁住传动轴 | magic:circle_frames、magic:circle_core | 合成 infusion_frame_t2 ×1 | gear_aluminum ×1 |
| magic:circle_echo | 谐场回涌 | magic:circle_outer | magic:rite_echo ×1 | 植物纤维 ×4 |
| magic:circle_harvest | 丰收窗口 | magic:circle_outer、magic:circle_wet | magic:rite_harvest ×1 | 石英 ×4 |
| magic:circle_double | 十字供阵 | magic:circle_meter | 放置 ritual_offering_stand ×2；持有 ritual_trigger ×1 | 石英 ×3 |
| magic:circle_table | 把压机装进台架 | magic:circle_brace、magic:circle_press | 持有 infusion_table_t3 ×1 | 玻璃 ×4 |
| magic:circle_fields | 从保湿到收成 | magic:circle_harvest、magic:circle_echo | magic:rite_wet ×1；magic:rite_grow ×1；magic:rite_harvest ×1 | 植物纤维 ×6 |
| magic:circle_burst | 外圈满载 | magic:circle_echo、magic:circle_double | 放置 ritual_offering_stand ×4；持有 herb_bundle ×3 | 植物纤维 ×4 |
| magic:circle_bricks | 停机备件 | magic:circle_press、magic:circle_double | 交付 stabilizer_brick ×2 | plate_brass ×2 |
| magic:circle_feed | 接入供料口 | magic:circle_table、magic:circle_refill | 放置 infusion_table_t3 ×1；放置 essence_supply_port ×1 | plate_bronze ×2 |
| magic:circle_outpost | 分设第二座祭台 | magic:circle_shop、magic:circle_fields | 放置 ritual_altar ×1；放置 ritual_circle_r3 ×1；放置 ritual_offering_stand ×2 | 岩石 ×8 |
| magic:circle_dispatch | 给两座工坊配件 | magic:circle_burst、magic:circle_vent | 交付 stable_core ×6 | plate_brass ×2 |
| magic:circle_switch | 从压砖切回召材 | magic:circle_bricks | 挖掘 stability_press ×1；放置 ritual_circle_mark ×1 | 石英 ×3 |
| magic:circle_auto | 样板交给机械臂 | magic:circle_feed | 放置 infusion_arm_t1 ×1；持有 infusion_pattern ×1 | rod_bronze ×4 |
| magic:circle_stock | 框架成批交货（可选） | magic:circle_auto | 交付 infusion_frame_t1 ×8 | plate_bronze ×4 |
| magic:circle_plant | 整套工坊出厂 | magic:circle_dispatch、magic:circle_auto、magic:circle_switch、magic:circle_outpost | 交付 infusion_table_t3 ×1；交付 instability_indicator ×1；交付 free_essence_vent ×1；交付 stability_press ×1 | plate_aluminum ×4 |
