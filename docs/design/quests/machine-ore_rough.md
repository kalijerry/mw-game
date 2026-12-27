# 粗选矿（machine:ore_rough）

共 10 个任务。本文件由任务数据生成，不要手改。

| 任务 | 标题 | 前置 | 完成条件 | 奖励 |
| --- | --- | --- | --- | --- |
| machine:rough_washer | 第一台洗选机 |  | 放置 washer_t1 ×1 | 传动轴 ×4 |
| machine:rough_washed | 洗出来的矿 | machine:rough_washer | 持有 washed_iron 或 washed_copper 或 washed_tin ×32 | 煤块 ×16 |
| machine:rough_tailings | 尾砂攒起来 | machine:rough_washer | 持有 tailings ×64 | 经验 20 |
| machine:rough_sieve | 架起筛分机 | machine:rough_washed | 放置 sieve_t2 ×1 | 齿轮 ×4 |
| machine:rough_quartz | 尾砂再淘一遍 | machine:rough_tailings | 持有 powder_quartz ×32 | 经验 30 |
| machine:rough_tail_supply | 尾砂交给工地 | machine:rough_tailings | 交付 tailings ×128 | 黏土 ×16 |
| machine:rough_sized | 筛分矿 | machine:rough_sieve | 持有 sized_iron 或 sized_copper 或 sized_tin ×64 | 煤块 ×16 |
| machine:rough_table | 重选台 | machine:rough_sized | 放置 shaking_table_t2 ×1 | iron_plate ×8 |
| machine:rough_heavy | 台面上的重砂 | machine:rough_table | 持有 heavy_sand ×8 | 经验 30 |
| machine:rough_tin | 重砂里有锡 | machine:rough_heavy | 持有 powder_tin ×8 | iron_plate ×8 |
