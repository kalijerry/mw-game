# 铁甲蒸汽军舰：风格样稿

给做海战内容的人当画风参考（Issue #5881）。**样稿，需求方还没认可**，不进默认材质包，也不要照着批量铺开。用建模软件 5.0 以上打开。

| 文件 | 内容 |
| --- | --- |
| `naval_ship.bbmodel` | 整舰，约 117 格长、18 格宽 |
| `naval_ship_hit.bbmodel` | 同一条船受损：水线破口、翻开的钢板、裂缝、凹陷、掉铆钉 |
| `naval_gun_main.bbmodel`、`naval_gun_main_hit.bbmodel` | 双联主炮塔，完好与受损 |
| `naval_gun_small.bbmodel` | 带护盾的副炮 |
| `naval_chimney.bbmodel` | 烟囱和通风筒 |
| `naval_anchor_gear.bbmodel` | 锚机和锚 |
| `naval_tower.bbmodel` | 指挥塔、舰桥和桅杆 |
| `naval_plates.bbmodel` | 钢板对比墙。正面从左到右为铆接横铺、铆接竖铺、焊接横铺、焊接竖铺。上排完好，下排受损 |
| `naval_plate_riv_h.bbmodel`、`naval_plate_riv_v.bbmodel` | 两格铆接板，横铺和竖铺。对应的 `_hit` 稿沿接缝翻开，保留未脱落的钉头 |
| `naval_plate_weld_h.bbmodel`、`naval_plate_weld_v.bbmodel` | 两格焊接板，横铺和竖铺。对应的 `_hit` 稿沿板材铺向开裂 |

拼船壳时直接用单板。完好板正面朝北，背面位于 Z = 16。横铺占 2 × 1 × 1 格，竖铺占 1 × 2 × 1 格。沿长边每隔 32 单位复制一块，下一排或下一列错开 16 单位即可错缝。受损时换用文件名带 `_hit` 的对应板件，保持原点和朝向不变。用 `tools/gen_naval_samples.py` 的 `panels.json` 场景检查拼接。

- 1 格 = 16 单位。整舰的舰艏朝 X 正向，水线离模型底约 3 格。
- 整舰是由单件拼成的一份模型，改单件不会自动带到整舰里。
- 钢板一块一个长方体，朝向和受损状态靠贴图名区分（`rig_nv_<漆色>_<riv 或 weld>_<h 或 v>_<a 或 b>[_dent、crack、scorch、pop]`）。
- 游戏按面铺贴图、不读 UV，软件里长面上的贴图会被拉伸，和游戏里看到的不完全一样。
- 脚本原稿在 `tools/pack_rigs_naval*.py` 和 `tools/pack_naval_tiles.py`。同名工程文件会顶替脚本造型。
