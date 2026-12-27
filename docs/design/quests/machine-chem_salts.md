# 酸碱盐（machine:chem_salts）

共 11 个任务。本文件由任务数据生成，不要手改。

| 任务 | 标题 | 前置 | 完成条件 | 奖励 |
| --- | --- | --- | --- | --- |
| machine:salt_cell | 盐水电解槽 |  | 放置 electrolyzer_t3 ×1 | wire ×16 |
| machine:reactor | 化工控制器 |  | 放置 chem_controller_t2 或 chem_controller_t3 或 chem_controller_t4 或 chem_controller_t5 或 chem_controller_t6 ×1 | iron_plate ×8 |
| machine:sea_salt | 蒸水取盐 | machine:salt_cell | 持有 salt ×16 | 经验 20 |
| machine:sulfur_feed | 备硫 | machine:reactor | 持有 powder_sulfur 或 硫磺 或 硫矿石 ×32 | 经验 20 |
| machine:contact_catalyst | 催化剂 | machine:reactor | 持有 catalyst ×16 | plate_aluminum ×8 |
| machine:first_lye | 盐水出碱 | machine:sea_salt | 交付 lye ×8 | salt ×16 |
| machine:magnesium_salt | 别扔氯化镁 | machine:sea_salt | 持有 magnesium_chloride ×8 | 经验 20 |
| machine:acid_etching | 硫酸蚀刻线 | machine:sulfur_feed、machine:contact_catalyst | 放置 pcb_etcher_t4 ×1 | catalyst ×4 |
| machine:acid_copper | 硫酸铜电解 | machine:sulfur_feed、machine:contact_catalyst | 放置 copper_cell_t4 ×1 | catalyst ×4 |
| machine:brine_hall | 电解槽成排 | machine:first_lye | 放置 electrolyzer_t3 ×4 | salt ×32 |
| machine:lye_supply | 长期交碱（可选） | machine:brine_hall | 交付 lye ×64 | 经验 60 |
