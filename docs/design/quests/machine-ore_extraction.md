# 多级萃取线（machine:ore_extraction）

共 7 个任务。本文件由任务数据生成，不要手改。

| 任务 | 标题 | 前置 | 完成条件 | 奖励 |
| --- | --- | --- | --- | --- |
| machine:extract_head | 立起头槽 |  | 放置 extraction_head ×1 | plate_steel ×16 |
| machine:extract_six | 先接六级 | machine:extract_head | 放置 settler_stage ×6 | plate_rubber ×16 |
| machine:extract_samarium | 先把钐切出来 | machine:extract_six、machine:rare_groups | 机器产出 oxide_samarium ×16 | iron_dust ×32 |
| machine:extract_platinum | 铑铱过线 | machine:extract_samarium | 机器产出 powder_rhodium ×12 | plate_titanium ×8 |
| machine:extract_recover | 废溶剂蒸回来 | machine:extract_samarium | 机器产出 solvent 64000 毫升 | 煤块 ×64 |
| machine:extract_light | 四种氧化物一次分开 | machine:extract_platinum | 机器产出 oxide_praseodymium ×32 | wire ×64 |
| machine:extract_heavy | 重稀土过线 | machine:extract_light | 机器产出 oxide_dysprosium ×40 | refractory_brick ×32 |
