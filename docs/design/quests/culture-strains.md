# 菌种培养（culture:strains）

共 17 个任务。本文件由任务数据生成，不要手改。

| 任务 | 标题 | 前置 | 完成条件 | 奖励 |
| --- | --- | --- | --- | --- |
| culture:vat_first | 培养罐 | husbandry:bee_first_spin | 放置 ferment_vat 或 culture_vat_t3 ×1 | sawdust ×8 |
| culture:strain_yeast | 酵母菌种 | culture:vat_first | 合成 strain_yeast ×1 | bone_meal ×4 |
| culture:strain_enzyme | 酶菌菌种 | culture:vat_first | 合成 strain_enzyme ×1 | 玻璃 ×4 |
| culture:strain_culture | 培养菌菌种 | culture:vat_first | 合成 strain_culture ×1 | honey ×4 |
| culture:strain_cellulose | 纤维素菌菌种 | culture:strain_yeast | 合成 strain_cellulose ×1 | sawdust ×8 |
| culture:strain_lactic | 乳酸菌菌种 | culture:strain_yeast | 合成 strain_lactic ×1 | bone_meal ×4 |
| culture:strain_acetic | 醋酸菌菌种 | culture:strain_yeast | 合成 strain_acetic ×1 | 玻璃 ×4 |
| culture:strain_leach | 浸出菌菌种 | culture:strain_culture | 合成 strain_leach ×1 | honey ×4 |
| culture:strain_fixer | 固氮菌菌种 | culture:strain_culture | 合成 strain_fixer ×1 | sawdust ×8 |
| culture:medium_stock | 培养基常备 | culture:strain_culture | 持有 culture_medium ×16 | 玻璃 ×4 |
| culture:biomass_feed | 生物质供应 | culture:strain_cellulose | 持有 biomass ×32 | bone_meal ×4 |
| culture:cheese_line | 奶酪产线 | culture:strain_lactic | 交付 cheese ×64 | honey ×4 |
| culture:vinegar_line | 酿醋 | culture:strain_acetic | 交付 vinegar ×32 | sawdust ×8 |
| culture:leach_line | 尾砂浸矿 | culture:strain_leach | 交付 fines_copper ×16；交付 fines_nickel ×8 | bone_meal ×4 |
| culture:fixer_line | 生物肥 | culture:strain_fixer | 交付 fertilizer ×64 | honey ×4 |
| culture:leach_residue | 浸出渣回收 | culture:leach_line | 持有 leach_residue ×16；持有 slag ×8 | 玻璃 ×4 |
| culture:vat_row | 八缸并排 | culture:cheese_line、culture:leach_line、culture:fixer_line | 放置 ferment_vat 或 culture_vat_t3 ×8 | sawdust ×8 |
