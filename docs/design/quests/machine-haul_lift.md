# 吊装与预拼（machine:haul_lift）

共 9 个任务。本文件由任务数据生成，不要手改。

| 任务 | 标题 | 前置 | 完成条件 | 奖励 |
| --- | --- | --- | --- | --- |
| machine:haul_crane | 桅杆吊 |  | 放置 haul_crane ×1 | gear_brass ×4 |
| machine:haul_cradles | 支座吊具 |  | 持有 haul_cradle ×4 | iron_plate ×16 |
| machine:haul_big_crane | 重型吊机 | machine:haul_crane | 放置 haul_crane_heavy ×1 | plate_steel ×8 |
| machine:haul_jigs | 预拼场 | machine:haul_cradles | 放置 haul_jig ×5 | plate_steel ×4 |
| machine:haul_tandem | 两台抬吊 | machine:haul_crane | haul:tandem ×1 | gear_brass ×8 |
| machine:haul_split | 拆开运过去 | machine:haul_jigs | haul:split ×1 | iron_plate ×8 |
| machine:haul_banks | 一片变电场 | machine:haul_big_crane | haul:delivered/transformer ×8 | cable_t4 ×4 |
| machine:haul_section | 整段合拢 | machine:haul_big_crane | haul:delivered/section ×1 | plate_steel ×16 |
| machine:haul_section_more | 批量整段 | machine:haul_section | haul:delivered/section ×8 | plate_steel ×32 |
