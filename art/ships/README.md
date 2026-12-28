# 铁甲蒸汽军舰：风格样稿

给做海战内容的人当画风参考（Issue #5881）。维护者已认可这个方向，可以照着铺开批量做；样稿只是起点，不限制自己发挥。造型一律用 `.bbmodel`。用建模软件 5.0 以上打开。

| 文件 | 内容 |
| --- | --- |
| `naval_ship.bbmodel` | 整舰，约 117 格长、18 格宽 |
| `naval_ship_hit.bbmodel` | 同一条船受损：水线破口、翻开的钢板、裂缝、凹陷、掉铆钉 |
| `naval_gun_main.bbmodel`、`naval_gun_main_hit.bbmodel` | 双联主炮塔，完好与受损 |
| `naval_gun_small.bbmodel` | 带护盾的副炮 |
| `naval_chimney.bbmodel` | 烟囱和通风筒 |
| `naval_anchor_gear.bbmodel` | 锚机和锚 |
| `naval_tower.bbmodel` | 指挥塔、舰桥和桅杆 |
| `naval_plates.bbmodel` | 钢板对比墙，模型正面从右到左：铆接横铺、铆接竖铺、焊接横铺、焊接竖铺；上排完好，下排受损 |

- 1 格 = 16 单位。整舰的舰艏朝 X 正向，水线离模型底约 3 格。
- 整舰是由单件拼成的一份模型，改单件不会自动带到整舰里。
- 钢板一块一个长方体，朝向和受损状态靠贴图名区分（`rig_nv_<漆色>_<riv 或 weld>_<h 或 v>_<a 或 b>[_dent、crack、scorch、pop]`）。
- 游戏按面铺贴图、不读 UV，软件里长面上的贴图会被拉伸，和游戏里看到的不完全一样。
- 脚本原稿在 `tools/pack_rigs_naval*.py` 和 `tools/pack_naval_tiles.py`。同名工程文件会顶替脚本造型。
