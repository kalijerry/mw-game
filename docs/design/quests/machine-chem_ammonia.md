# 合成氨与硝化（machine:chem_ammonia）

共 7 个任务。本文件由任务数据生成，不要手改。

| 任务 | 标题 | 前置 | 完成条件 | 奖励 |
| --- | --- | --- | --- | --- |
| machine:hydrogen_supply | 制氢 |  | 放置 electrolyzer_t2 ×1 | wire ×16 |
| machine:nitrogen_supply | 分离空气 |  | 放置 air_separator_t2 ×1 | iron_plate ×8 |
| machine:first_fertilizer | 第一批肥料 | machine:hydrogen_supply、machine:nitrogen_supply、machine:contact_catalyst | 持有 fertilizer ×32 | catalyst ×8 |
| machine:nitration | 混酸硝化 | machine:first_fertilizer | 持有 nitro_compound ×8 | 石灰岩 ×32 |
| machine:fertilizer_supply | 长期供肥（可选） | machine:first_fertilizer | 交付 fertilizer ×128 | 经验 60 |
| machine:nitro_blasting | 硝化炸药 | machine:nitration | 合成 炸药 ×8 | 经验 40 |
| machine:nitro_supply | 长期交硝化料（可选） | machine:nitration | 交付 nitro_compound ×32 | 石灰岩 ×32 |
