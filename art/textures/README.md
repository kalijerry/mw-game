# 平面贴图原件

物品图标、界面、方块颜色图、材质图和色图放在 `art/textures/`。用建模软件编辑 `.bbmodel` 中的内嵌贴图，也支持直接放同名 `.png`。一个目录里同名只留一份。请使用自己画的素材。

## 选包与精度

每档的数字表示一格的像素边长。以方块 `stone` 为例，颜色图放在下表目录，配套材质图在同目录命名为 `stone_m.bbmodel`。物品图标把 `block` 换成 `item`。

| 每格像素 | 默认像素版 | 现代写实版 |
| --- | --- | --- |
| 16 | `default/block/stone.bbmodel` | `modern/sizes/16/block/stone.bbmodel` |
| 32 | `default/sizes/32/block/stone.bbmodel` | `modern/sizes/32/block/stone.bbmodel` |
| 64 | `default/sizes/64/block/stone.bbmodel` | `modern/sizes/64/block/stone.bbmodel` |
| 128 | `default/sizes/128/block/stone.bbmodel` | `modern/sizes/128/block/stone.bbmodel` |
| 256 | `default/sizes/256/block/stone.bbmodel` | `modern/sizes/256/block/stone.bbmodel` |

- 默认包的 16 档还可以来自方块工程文件。已有方块、生物或人物原件带着的贴图仍由对应工程维护。默认包整批导出会跳过它们，同档另存的方块贴图与已画过的内嵌贴图冲突时会报错。
- 默认包 32、64 档优先使用单独绘制的原件。没有单独画时，改过的 16 档平面原件按整数倍放大，其余照原有脚本生成。128、256 档只写单独提供的贴图，缺图由客户端缩放包内基础图。
- 写实版保留 `modern/block/` 与 `modern/item/` 中原有的基础图，未提供的仍由生成器从默认包 32 档制作。基础包标称 256，现有图中也有更小的尺寸。某档没提供时使用基础图，基础图也不存在时沿用下层。同名的显式分档只影响所选档位。
- 动画条保留帧数，两格宽的草叶按两倍边长作画。`default/gui/`、`colormaps/`、`font/` 和 `templates/` 沿用各自尺寸，不在精度目录里分档。方块图标如果有自己的原件，改方块时请一并检查。

## 材质图

方块颜色图和材质图同名配对、同档同尺寸。单独提供某档时建议两张一起画。只替换颜色时，该档不会沿用底下旧画的材质图。默认包常规生成流程仍可按颜色生成材质。

`_m` 的 R 是光滑度，G 是金属遮罩（只取 0 或 255），B 是发光，A 是高度（1 到 255）。四通道按数值保存。请勿给高度做透明混合或预乘。物品图标没有这层材质，水和岩浆的表面由专用着色器控制。

## 导出、生成和核对

只提交原件即可，成品由每天的同步 PR 生成（见上一级 `README.md`）；下面的生成命令用于本机预览。

在仓库根目录运行。导出支持包、目录、具体贴图或带 `*` 的名字。已有原件不会被覆盖。整包导出不会自动导出精度目录，想取某一档的成品时在选择路径里写上 `sizes`。

方块工程里只有颜色图时，可以单独取同名材质图，例如下面的 `stone_m`。也可以用 `'default/block/*_m'` 选择整组材质图。

    python3 -B tools/texture_model.py export default/block/stone_m
    python3 -B tools/texture_model.py export default/item/iron_ingot
    python3 -B tools/texture_model.py export --png default/gui
    python3 -B tools/texture_model.py export default/sizes/32/item/iron_ingot
    python3 -B tools/texture_model.py check
    python3 -B tools/gen_default_pack.py
    python3 -B tools/gen_modern_pack.py
    python3 -B tools/check_pack.py assets/packs/default assets/packs/modern
    python3 -B tools/texture_model.py tiers modern/block/stone

成品在 `assets/packs/<包名>/` 下，对应目录多一级 `textures`。例如 `modern/sizes/64/textures/block/stone.png`。生成时会清理默认 128、256 档和写实各档中已撤下原件的成品，请勿直接在成品目录作画。`tiers` 分别列出每档的平面原件来源和当前磁盘上会读取的文件。若原件刚改过，请先重新生成。没有单独原件的档不能据此算作已经重绘。

历史浮雕层的 `relief/block/` 原件保留，普通写实版生成不再写该层。离线重建时明确指定两个输出目录。

    python3 -B tools/gen_modern_pack.py target/preview/modern target/preview/relief
