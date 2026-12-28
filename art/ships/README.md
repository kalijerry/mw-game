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

- 1 格 = 16 单位。整舰的舰艏朝 X 正向，水线离模型底约 3 格。
- 整舰是由单件拼成的一份模型，改单件不会自动带到整舰里。
- 钢板一块一个长方体，朝向和受损状态靠贴图名区分（`rig_nv_<漆色>_<riv 或 weld>_<h 或 v>_<a 或 b>[_dent、crack、scorch、pop]`）。
- 游戏按面铺贴图、不读 UV，软件里长面上的贴图会被拉伸，和游戏里看到的不完全一样。
- 脚本原稿在 `tools/pack_rigs_naval*.py` 和 `tools/pack_naval_tiles.py`。同名工程文件会顶替脚本造型。

## 用桌面客户端复拍

在仓库根目录运行 `python3 -B tools/gen_naval_samples.py target/naval`。脚本读取上面九份工程稿和内嵌贴图，生成独立的贴图层和拍摄场景。

设 `MW_PACK=target/naval`，再设 `MW_RIGS=target/naval/ship.json`，运行 `mw-game --top --snapshot target/naval/frame.png`。客户端按镜头名保存 PNG。更换 `MW_RIGS` 的文件名可拍其他场景。

| 场景 | 看什么 |
| --- | --- |
| `ship.json`、`ship-hit.json` | 两稿同机位。对照 `ship-whole` 和 `hit-whole` 看整舰，`ship-breach` 和 `hit-breach` 看水线破口 |
| `guns.json`、`parts.json` | 双联主炮受损前后，副炮、烟囱、指挥塔与锚机 |
| `plates.json`、`plates-near.json` | 铆接板沿接缝翻开、掉钉，焊接板沿铺向开裂 |

整舰模型实长约 117.9 格，计入突出部件后占 119 × 33 × 22 格（东西、上下、南北）。受损画面来自静态工程稿，未模拟炮击和进水。
