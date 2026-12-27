# 制浆与回收（machine:paper_pulp）

共 15 个任务。本文件由任务数据生成，不要手改。

| 任务 | 标题 | 前置 | 完成条件 | 奖励 |
| --- | --- | --- | --- | --- |
| machine:paper_terminal | 造纸厂立项 | machine:ti_plate | 放置 plant_terminal_paper ×1 | 原木 ×16 |
| machine:paper_chipper | 削片机 | machine:paper_terminal | 放置 paper_chipper_t5 ×1 | 原木 ×16 |
| machine:paper_chips | 备一仓木片 | machine:paper_chipper | 持有 wood_chip ×64 | wood_chip ×16 |
| machine:paper_grinder | 磨机械浆 | machine:paper_chipper | 放置 paper_grinder_t5 ×1 | wood_chip ×16 |
| machine:paper_digester | 蒸煮锅 | machine:paper_chips、machine:salt_cell | 放置 paper_digester_t5 ×1 | lye ×8 |
| machine:paper_evaporator | 浓缩黑液 | machine:paper_digester | 放置 paper_evaporator_t5 ×1 | wood_chip ×16 |
| machine:paper_washer | 洗浆 | machine:paper_digester | 放置 paper_washer_t5 ×1 | brown_stock ×8 |
| machine:paper_recovery | 回收炉 | machine:paper_evaporator | 放置 paper_recovery_boiler_t5 ×1 | wood_chip ×32 |
| machine:paper_kraft | 化学浆供货 | machine:paper_washer | 交付 kraft_pulp ×32 | 原木 ×32 |
| machine:paper_causticize | 苛化回碱 | machine:paper_recovery | 放置 paper_causticizer_t5 ×1 | 生石灰 ×8 |
| machine:paper_saveall | 白水回收机 | machine:paper_grinder、machine:paper_washer | 放置 paper_saveall_t5 ×1 | wood_chip ×16 |
| machine:paper_chlorine | 氯漂塔 | machine:paper_washer | 放置 paper_bleach_chlorine_t5 ×1 | kraft_pulp ×8 |
| machine:paper_lime | 白泥回窑 | machine:paper_causticize | 放置 paper_lime_kiln_t5 ×1 | 生石灰 ×8 |
| machine:paper_oxygen | 氧漂塔 | machine:paper_washer | 放置 paper_bleach_oxygen_t5 ×1 | kraft_pulp ×8 |
| machine:paper_white | 白浆入库 | machine:paper_chlorine | 持有 bleached_pulp ×32 | kraft_pulp ×8 |
