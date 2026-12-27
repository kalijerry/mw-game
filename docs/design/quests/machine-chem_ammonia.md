# 合成氨与硝化（machine:chem_ammonia）

共 25 个任务。本文件由任务数据生成，不要手改。

| 任务 | 标题 | 前置 | 完成条件 | 奖励 |
| --- | --- | --- | --- | --- |
| machine:hydrogen_supply | 制氢 |  | 放置 electrolyzer_t2 ×1 | wire ×16 |
| machine:nitrogen_supply | 分离空气 |  | 放置 air_separator_t2 ×1 | iron_plate ×8 |
| machine:bone_acid | 骨粉制磷酸 | machine:make_nitric | 机器产出 phosphoric_acid 2000 毫升 | bone_meal ×16 |
| machine:make_hydrogen | 攒氢 | machine:hydrogen_supply | 机器产出 hydrogen 12000 毫升 | wire ×16 |
| machine:first_fertilizer | 第一批肥料 | machine:hydrogen_supply、machine:nitrogen_supply、machine:contact_catalyst | 机器产出 fertilizer ×32，用ammonia | catalyst ×8 |
| machine:make_nitrogen | 攒氮 | machine:nitrogen_supply | 机器产出 nitrogen 4000 毫升 | iron_plate ×8 |
| machine:coke_gasify | 焦炭造气 | machine:reactor、machine:nitrogen_supply | 机器产出 syngas 6000 毫升 | coke ×8 |
| machine:compound_fertilizer | 氨磷复合肥 | machine:bone_acid | 机器产出 fertilizer_rich ×16 | fertilizer ×16 |
| machine:gypsum_wall | 石膏抹墙 | machine:bone_acid | 机器产出 白灰墙 ×32 | 木板 ×32 |
| machine:nitration | 混酸硝化 | machine:first_fertilizer | 持有 nitro_compound ×8 | 石灰岩 ×32 |
| machine:fertilizer_supply | 长期供肥（可选） | machine:first_fertilizer | 交付 fertilizer ×128 | 经验 60 |
| machine:make_ammonia | 合成氨 | machine:make_hydrogen、machine:make_nitrogen、machine:contact_catalyst | 放置 chem_controller_t3 ×1；机器产出 ammonia 4000 毫升 | catalyst ×8 |
| machine:water_shift | 变换 | machine:coke_gasify | 机器产出 shifted_gas 8000 毫升 | coke ×8 |
| machine:rich_supply | 浓肥供货（可选） | machine:compound_fertilizer | 交付 fertilizer_rich ×32 | bone_meal ×16 |
| machine:nitro_blasting | 硝化炸药 | machine:nitration | 合成 炸药 ×8 | 经验 40 |
| machine:make_nitric | 氨氧化 | machine:make_ammonia | 机器产出 nitric_acid 4000 毫升 | catalyst ×8 |
| machine:nitro_supply | 长期交硝化料（可选） | machine:nitration | 交付 nitro_compound ×32 | 石灰岩 ×32 |
| machine:ammonia_supply | 氨不断线（可选） | machine:make_ammonia | 机器产出 ammonia 32000 毫升 | catalyst ×8 |
| machine:decarbonation | 碱洗脱碳 | machine:water_shift、machine:first_lye | 机器产出 soda_ash ×4 | lye ×4 |
| machine:nitric_supply | 硝酸备货（可选） | machine:make_nitric | 机器产出 nitric_acid 32000 毫升 | 石灰岩 ×32 |
| machine:pressure_loop | 升压合成回路 | machine:make_ammonia | 放置 chem_controller_t4 或 chem_controller_t5 或 chem_controller_t6 ×1；机器产出 ammonia 16000 毫升 | catalyst ×8 |
| machine:soda_glass | 纯碱熔玻璃 | machine:decarbonation | 机器产出 玻璃 ×48 | 细沙 ×32 |
| machine:absorption_tower | 硝酸吸收塔 | machine:make_nitric | 放置 chem_controller_t4 或 chem_controller_t5 或 chem_controller_t6 ×1；机器产出 nitric_acid 16000 毫升 | catalyst ×8 |
| machine:rocket_oxidizer | 远行氧化剂 | machine:make_nitric | 机器产出 oxidizer ×8 | 石灰岩 ×32 |
| machine:coal_hydrogen_scale | 煤制氢上量（可选） | machine:decarbonation | 机器产出 syngas 48000 毫升 | lye ×8 |
