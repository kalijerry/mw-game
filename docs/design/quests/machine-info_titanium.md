# 钛（machine:info_titanium）

共 16 个任务。本文件由任务数据生成，不要手改。

| 任务 | 标题 | 前置 | 完成条件 | 奖励 |
| --- | --- | --- | --- | --- |
| machine:ti_sand | 淘出钛砂 |  | 持有 titanium_sand ×16 | coke ×8 |
| machine:mgcl2_seed | 第一批氯化镁 |  | 持有 magnesium_chloride ×4 | salt ×4 |
| machine:mg_cell | 电解出镁和氯 | machine:mgcl2_seed | 持有 magnesium ×12 | salt ×4 |
| machine:chlorinator | 架起铸造炉 | machine:ti_sand | 放置 foundry_controller_t3 ×1 | coke ×16 |
| machine:ti_sponge | 镁热还原出海绵钛 | machine:chlorinator、machine:mg_cell | 持有 titanium_sponge ×8 | magnesium ×6 |
| machine:brine | 电解盐水 | machine:mg_cell | 放置 electrolyzer_t3 ×1 | cable ×8 |
| machine:ti_ingot | 第一批钛锭 | machine:ti_sponge | 持有 ingot_titanium ×8 | plate_steel ×8 |
| machine:ti_plate | 钛板备料 | machine:ti_ingot | 持有 plate_titanium ×64 | 齿轮 ×8 |
| machine:ti_gear | 钛齿轮备料 | machine:ti_ingot | 持有 gear_titanium ×32 | rod_stainless ×8 |
| machine:ti_rod | 钛杆备料 | machine:ti_ingot | 持有 rod_titanium ×32 | plate_stainless ×8 |
| machine:ti_casing | 五档机壳 | machine:ti_plate | 持有 casing_t5 ×1 | casing_t4 ×1 |
| machine:ti_drive | 五档驱动件 | machine:ti_gear、machine:ti_rod | 持有 drive_t5 ×1 | gear_titanium ×4 |
| machine:caster_scale | 高档铸造机 | machine:ti_plate | 放置 caster_t5 ×1 | plate_titanium ×8 |
| machine:ti_stock | 钛线验收 | machine:ti_casing、machine:ti_drive | 交付 plate_titanium ×256 | control_board_t5 ×2 |
| machine:component5 | 组件线 | machine:ti_drive | 放置 component_line_controller_t5 ×1 | rod_titanium ×16 |
| machine:actuator5 | 五档执行件 | machine:component5 | 持有 actuator_t5 ×8 | gear_titanium ×16 |
