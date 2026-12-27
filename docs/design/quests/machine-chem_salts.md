# 酸碱盐（machine:chem_salts）

共 34 个任务。本文件由任务数据生成，不要手改。

| 任务 | 标题 | 前置 | 完成条件 | 奖励 |
| --- | --- | --- | --- | --- |
| machine:salt_cell | 盐水电解槽 |  | 放置 electrolyzer_t3 ×1 | wire ×16 |
| machine:reactor | 化工控制器 |  | 放置 chem_controller_t2 或 chem_controller_t3 或 chem_controller_t4 或 chem_controller_t5 或 chem_controller_t6 ×1 | iron_plate ×8 |
| machine:ammonia_soda | 氨碱法出纯碱 | machine:make_brine、machine:make_ammonia | 机器产出 ammonium_liquor 2000 毫升 | 石灰岩 ×16 |
| machine:dichloroethane | 氯气接乙烯 | machine:make_chlorine、machine:reactor | 机器产出 dichloroethane 2000 毫升 | catalyst ×4 |
| machine:two_pass | 两转两吸：转化 | machine:make_sulfuric | 放置 chem_controller_t4 或 chem_controller_t5 或 chem_controller_t6 ×1；机器产出 converter_gas 4000 毫升 | powder_sulfur ×32 |
| machine:persulfate | 电解过硫酸 | machine:sulfuric_supply | 放置 electrolyzer_t4 ×1；机器产出 persulfate_liquor 2000 毫升 | powder_sulfur ×32 |
| machine:make_brine | 第一槽盐水 | machine:sea_salt | 机器产出 brine 2000 毫升 | salt ×8 |
| machine:sea_salt | 蒸水取盐 | machine:salt_cell | 持有 salt ×16 | 经验 20 |
| machine:sulfur_feed | 备硫 | machine:reactor | 持有 powder_sulfur 或 硫磺 或 硫矿石 ×32 | 经验 20 |
| machine:contact_catalyst | 催化剂 | machine:reactor | 持有 catalyst ×16 | plate_aluminum ×8 |
| machine:lime_milk | 化石灰乳 | machine:ammonia_soda | 机器产出 lime_milk 4000 毫升 | 熟石灰 ×16 |
| machine:soda_stock | 纯碱备货（可选） | machine:ammonia_soda | 交付 soda_ash ×32 | 石灰岩 ×16 |
| machine:vinyl_crack | 裂解出氯乙烯 | machine:dichloroethane | 放置 tower_controller_t3 ×1；机器产出 vinyl_chloride 1000 毫升 | pipe ×16 |
| machine:double_absorption | 两转两吸：吸收 | machine:two_pass | 放置 tower_controller_t3 ×1；机器产出 converter_gas 16000 毫升 | pipe ×16 |
| machine:peroxide | 水解出双氧水 | machine:persulfate | 放置 tower_controller_t3 ×1；机器产出 hydrogen_peroxide 800 毫升 | pipe ×16 |
| machine:make_chlorine | 收住氯气 | machine:make_brine | 机器产出 chlorine 4000 毫升 | wire ×8 |
| machine:first_lye | 盐水出碱 | machine:sea_salt | 机器产出 lye ×8 | salt ×16 |
| machine:magnesium_salt | 别扔氯化镁 | machine:sea_salt | 持有 magnesium_chloride ×8 | 经验 20 |
| machine:acid_etching | 硫酸蚀刻线 | machine:sulfur_feed、machine:contact_catalyst | 放置 pcb_etcher_t4 ×1 | catalyst ×4 |
| machine:magnesium_recovery | 电解回收镁 | machine:magnesium_salt | 机器产出 magnesium ×12 | 经验 40 |
| machine:acid_copper | 硫酸铜电解 | machine:sulfur_feed、machine:contact_catalyst | 放置 copper_cell_t4 ×1 | catalyst ×4 |
| machine:catalyst_supply | 催化剂备货（可选） | machine:contact_catalyst | 机器产出 catalyst ×64 | plate_aluminum ×8 |
| machine:make_so2 | 烧硫 | machine:sulfur_feed | 机器产出 sulfur_dioxide 4000 毫升 | catalyst ×4 |
| machine:causticize | 苛化法制碱 | machine:lime_milk | 机器产出 lime_milk 8000 毫升；机器产出 lye ×16 | 生石灰 ×16 |
| machine:vinyl_plate | 浇塑料板 | machine:vinyl_crack | 机器产出 plate_plastic ×16 | plate_plastic ×4 |
| machine:tailings_leach | 尾砂浸铜 | machine:peroxide | 机器产出 hydrogen_peroxide 4000 毫升；机器产出 powder_copper ×32 | 铜锭 ×16 |
| machine:peroxide_scale | 双氧水扩产 | machine:peroxide | 机器产出 hydrogen_peroxide 16000 毫升 | catalyst ×8 |
| machine:make_hcl_gas | 合成氯化氢 | machine:make_chlorine、machine:reactor | 机器产出 hydrogen_chloride 4000 毫升 | iron_plate ×8 |
| machine:brine_hall | 电解槽成排 | machine:first_lye | 机器产出 brine 32000 毫升 | salt ×32 |
| machine:make_sulfuric | 接触法出酸 | machine:make_so2、machine:contact_catalyst | 机器产出 sulfuric_acid 4000 毫升 | catalyst ×4 |
| machine:vinyl_supply | 塑料板供货（可选） | machine:vinyl_plate | 交付 plate_plastic ×64 | catalyst ×8 |
| machine:make_hcl | 盐酸 | machine:make_hcl_gas | 机器产出 hydrochloric_acid 8000 毫升 | salt ×16 |
| machine:lye_supply | 长期交碱（可选） | machine:brine_hall | 交付 lye ×64 | 经验 60 |
| machine:sulfuric_supply | 硫酸不断线（可选） | machine:make_sulfuric | 机器产出 sulfuric_acid 64000 毫升 | 硫磺 ×32 |
