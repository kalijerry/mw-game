# 菌种与性状（light:farm_genes）

共 11 个任务。本文件由任务数据生成，不要手改。

| 任务 | 标题 | 前置 | 完成条件 | 奖励 |
| --- | --- | --- | --- | --- |
| light:g_cultures | 培养菌种 | light:p_cross | 持有 culture_medium ×8；持有 strain_yeast 或 strain_enzyme 或 strain_culture ×8 | sawdust ×8 |
| light:g_bank | 基因库 | light:g_cultures | 放置 gene_bank_t2 ×1 | iron_rod ×4 |
| light:g_temp | 耐温驯化剂 | light:g_cultures、light:b_honey | 持有 acclimation_temp ×8 | sawdust ×8 |
| light:g_humid | 耐湿驯化剂 | light:g_cultures、light:b_honey | 持有 acclimation_humid ×8 | honey ×8 |
| light:g_sample | 取样 | light:g_bank | 放置 sampler_t2 ×1；持有 culture_sample ×4 | bone_meal ×16 |
| light:g_seed_bank | 种子入库（可选） | light:p_green | farm:seed_bank ×8 | 小麦种子 ×8 |
| light:g_inject | 注入性状 | light:g_sample | 放置 injector_t2 ×1 | 桶 ×4 |
| light:g_breed | 温室杂交（可选） | light:g_seed_bank | farm:breed ×4 | fertilizer ×8 |
| light:g_incubate | 培养个体 | light:g_inject | 放置 incubator_t2 ×1；持有 culture_medium ×16 | 桶 ×4 |
| light:g_acclimate | 批量驯化 | light:g_inject、light:g_temp | 放置 acclimator_t3 ×1；持有 acclimation_temp 或 acclimation_humid ×16 | sawdust ×8 |
| light:g_synth | 定向合成（可选） | light:g_breed | farm:synth ×2 | culture_medium ×8 |
