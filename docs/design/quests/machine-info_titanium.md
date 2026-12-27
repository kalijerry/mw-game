# 钛（machine:info_titanium）

共 14 个任务。本文件由任务数据生成，不要手改。

| 任务 | 标题 | 前置 | 完成条件 | 奖励 |
| --- | --- | --- | --- | --- |
| machine:ti_sand | 淘出钛砂 |  | 持有 titanium_sand ×16 | coke ×8 |
| machine:mg_cell | 电解出镁和氯 |  | 持有 magnesium ×12 | salt ×4 |
| machine:chlorinator | 架起铸造炉 | machine:ti_sand | 放置 foundry_controller_t3 ×1 | coke ×16 |
| machine:ti_distill | 精馏四氯化钛 | machine:chlorinator | 机器产出 titanium_tetrachloride 1600 毫升 | coke ×8 |
| machine:ti_sponge | 真空蒸出海绵钛 | machine:ti_cake | 持有 titanium_sponge ×8 | magnesium ×6 |
| machine:ti_cake | 还原出钛坨 | machine:ti_distill、machine:mg_cell | 持有 titanium_cake ×16 | magnesium ×8 |
| machine:ti_ingot | 第一批钛锭 | machine:ti_sponge | 持有 ingot_titanium ×8 | plate_steel ×8 |
| machine:ti_plate | 钛板备料 | machine:ti_ingot | 持有 plate_titanium ×64 | 齿轮 ×8 |
| machine:ti_gear | 钛齿轮备料 | machine:ti_ingot | 持有 gear_titanium ×32 | rod_stainless ×8 |
| machine:ti_casing | 五档机壳 | machine:ti_plate | 交付 casing_t5 ×4 | casing_t4 ×1 |
| machine:ti_drive | 五档驱动件 | machine:ti_gear、machine:ti_ingot | 交付 drive_t5 ×4 | gear_titanium ×4 |
| machine:caster_scale | 高档铸造机 | machine:ti_plate | 放置 caster_t5 ×1 | plate_titanium ×8 |
| machine:ti_stock | 钛线验收 | machine:ti_casing、machine:ti_drive | 交付 plate_titanium ×256 | control_board_t5 ×2 |
| machine:actuator5 | 五档执行件 | machine:ti_drive | 持有 actuator_t5 ×8 | gear_titanium ×16 |
