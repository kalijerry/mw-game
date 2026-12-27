# 残油、沥青和废液（machine:chem_waste）

共 25 个任务。本文件由任务数据生成，不要手改。

| 任务 | 标题 | 前置 | 完成条件 | 奖励 |
| --- | --- | --- | --- | --- |
| machine:waste_flare | 副产火炬 | machine:reactor | 放置 flare_t3 ×1 | pipe ×8 |
| machine:waste_coolant | 惰性废液回收 | machine:reactor | 机器产出 coolant 4000 毫升 | pipe ×8 |
| machine:waste_coolant_line | 冷却液自给 | machine:waste_coolant | 机器产出 coolant 32000 毫升 | iron_tube ×8 |
| machine:waste_milk | 鲜奶浓缩 | machine:reactor | 机器产出 nutrient 4000 毫升，用fresh_milk | bran ×8 |
| machine:waste_acid_back | 废酸再生 | machine:reactor | 机器产出 sulfuric_acid 6000 毫升，用spent_acid | pipe ×16 |
| machine:waste_coke | 另一条路：焦化 | machine:waste_flare | 持有 coke ×32 | coke ×8 |
| machine:waste_scrap | 塑料边角 | machine:reactor | 持有 plastic_scrap ×16 | plastic_scrap ×4 |
| machine:waste_wax | 蜡油出塔 | machine:waste_flare | 机器产出 wax_oil 4000 毫升 | iron_tube ×8 |
| machine:waste_bitumen | 沥青液 | machine:waste_flare | 机器产出 bitumen 4000 毫升 | iron_plate ×8 |
| machine:waste_acid_kill | 石灰中和 | machine:reactor | 机器产出 waste_water 4000 毫升，用spent_acid | 石灰岩 ×16 |
| machine:waste_asphalt | 浇沥青料 | machine:waste_flare | 持有 asphalt ×8 | cloth ×4 |
| machine:waste_coke_supply | 石油焦供货 | machine:waste_coke | 交付 coke ×128 | coke ×16 |
| machine:waste_scrap_supply | 边角料回收 | machine:waste_scrap | 交付 plastic_scrap ×64 | sawdust ×8 |
| machine:waste_wax_line | 蜡油回炼 | machine:waste_wax | 机器产出 wax_oil 64000 毫升 | pipe ×16 |
| machine:waste_bitumen_line | 沥青连续出料 | machine:waste_bitumen | 机器产出 bitumen 32000 毫升 | cloth ×8 |
| machine:waste_warm_distill | 温水蒸馏 | machine:waste_coolant | 机器产出 distilled_water 9000 毫升，用warm_water | pipe ×16 |
| machine:waste_asphalt_supply | 沥青常供 | machine:waste_asphalt | 交付 asphalt ×64 | asphalt ×16 |
| machine:waste_felt | 防水卷材 | machine:waste_asphalt | 持有 waterproof_felt ×4 | iron_plate ×8 |
| machine:waste_tar_solid | 焦化的渣 | machine:waste_coke | 机器产出 tar_residue ×32 | coke ×16 |
| machine:waste_solvent_back | 溶剂回收 | machine:reactor | 机器产出 solvent 6000 毫升，用waste_solvent | fluid_pipe_t3 ×4 |
| machine:waste_floor | 铺地坪 | machine:waste_asphalt | 放置 stripe_floor ×16 |  |
| machine:waste_roof | 铺屋面 | machine:waste_felt | 放置 plant_roof ×24 |  |
| machine:waste_wax_crack | 蜡油裂化 | machine:waste_wax | 机器产出 naphtha 5000 毫升，用wax_oil | pipe ×16 |
| machine:waste_road | 铺一段沥青路 | machine:waste_asphalt | 放置 asphalt_road ×64 | 砾石 ×32 |
| machine:waste_modified_road | 改性路面 | machine:waste_road、machine:waste_scrap | 放置 modified_road ×128 | asphalt ×16 |
