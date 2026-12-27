# 合成氨与硝化（machine:chem_ammonia）

共 13 个任务。本文件由任务数据生成，不要手改。

| 任务 | 标题 | 前置 | 完成条件 | 奖励 |
| --- | --- | --- | --- | --- |
| machine:hydrogen_supply | 制氢 |  | 放置 electrolyzer_t2 ×1 | wire ×16 |
| machine:nitrogen_supply | 分离空气 |  | 放置 air_separator_t2 ×1 | iron_plate ×8 |
| machine:make_hydrogen | 攒氢 | machine:hydrogen_supply | 机器产出 hydrogen 12000 毫升 | wire ×16 |
| machine:first_fertilizer | 第一批肥料 | machine:hydrogen_supply、machine:nitrogen_supply、machine:contact_catalyst | 持有 fertilizer ×32 | catalyst ×8 |
| machine:make_nitrogen | 攒氮 | machine:nitrogen_supply | 机器产出 nitrogen 4000 毫升 | iron_plate ×8 |
| machine:nitration | 混酸硝化 | machine:first_fertilizer | 持有 nitro_compound ×8 | 石灰岩 ×32 |
| machine:fertilizer_supply | 长期供肥（可选） | machine:first_fertilizer | 交付 fertilizer ×128 | 经验 60 |
| machine:make_ammonia | 合成氨 | machine:make_hydrogen、machine:make_nitrogen、machine:contact_catalyst | 机器产出 ammonia 4000 毫升 | catalyst ×8 |
| machine:nitro_blasting | 硝化炸药 | machine:nitration | 合成 炸药 ×8 | 经验 40 |
| machine:make_nitric | 氨氧化 | machine:make_ammonia | 机器产出 nitric_acid 4000 毫升 | catalyst ×8 |
| machine:nitro_supply | 长期交硝化料（可选） | machine:nitration | 交付 nitro_compound ×32 | 石灰岩 ×32 |
| machine:ammonia_supply | 氨不断线（可选） | machine:make_ammonia | 机器产出 ammonia 32000 毫升 | catalyst ×8 |
| machine:nitric_supply | 硝酸备货（可选） | machine:make_nitric | 机器产出 nitric_acid 32000 毫升 | 石灰岩 ×32 |
