# 电气时代：催化炼制（machine:electric_refining）

共 8 个任务。本文件由任务数据生成，不要手改。

| 任务 | 标题 | 前置 | 完成条件 | 奖励 |
| --- | --- | --- | --- | --- |
| machine:cracking_catalyst | 压裂化催化剂 |  | 机器产出 cracking_catalyst ×16 | powder_quartz ×16 |
| machine:hot_catalyst | 把催化剂烧热 | machine:cracking_catalyst | 机器产出 hot_cracking_catalyst ×8 | alumina ×16 |
| machine:cat_crack | 蜡油催化裂化 | machine:hot_catalyst | 机器产出 cat_vapor 16000 毫升 | plate_aluminum ×16 |
| machine:cat_regen | 烧焦再生 | machine:cat_crack | 机器产出 hot_cracking_catalyst ×64 | cracking_catalyst ×8 |
| machine:cat_split | 分出汽油和烯烃 | machine:cat_crack | 机器产出 cat_gasoline 16000 毫升 | 铁锭 ×32 |
| machine:slurry_black | 油浆做炭黑 | machine:cat_split | 机器产出 carbon_black ×32 | raw_rubber ×16 |
| machine:alkylate | 丁烯做烷基化油 | machine:cat_split | 机器产出 alkylate 8000 毫升 | 硫磺 ×16 |
| machine:gasoline | 调和车用汽油 | machine:alkylate | 机器产出 gasoline 32000 毫升 | cable_t4 ×4 |
