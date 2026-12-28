# art/textures/：平面贴图原件

物品图标、界面、方块贴图、材质图、色图的原件放这里。文件在就以它为准，重新生成默认包不会盖掉。
每张可以是 `.bbmodel`（建模软件里画），也可以直接放 `.png`（Photoshop 等画图软件），**同名只留一个**。
画风不限，只要游戏读得了、是自己画的。

## 用法

    python3 -B tools/texture_model.py export default/item/iron_ingot   # 导出成工程文件
    python3 -B tools/texture_model.py export --png default/gui         # 整个目录导出成 PNG
    python3 -B tools/texture_model.py check                            # 能不能进游戏
    python3 -B tools/gen_default_pack.py                               # 转进默认包
    python3 -B tools/gen_modern_pack.py                                # 转进现代版和浮雕版

选择可以是整包（`default`、`modern`、`relief`）、目录、单张或带 `*` 的写法。已经有原件的不会被覆盖。

## 目录

    art/textures/default/item|gui|block|colormaps|font|templates/
    art/textures/default/sizes/32|64/item|block/     # 只放想单独画的细尺寸
    art/textures/modern/item|block/
    art/textures/relief/block/

和 `assets/packs/<包名>/` 同名对应，只是去掉了中间的 `textures`。

## 几条规则

- **尺寸**：默认包以 16 像素那张为主。没单独画 32、64 时：16 那张没改过，细尺寸照旧由脚本画；改过就由它放大。
  动画长条、两倍宽的叶簇照原图的长宽画。
- **现代版**有自己的原件；没放原件的照旧从默认包 32 那档生成。
- **材质图** `_m.png`：R 光滑度、G 金属（只能 0 或 255）、B 发光、A 高度（1 到 255）。
  A 是高度不是透明度，画图软件按透明处理半透明像素时可能改到颜色，改完看一下。
- 方块工程文件（`art/blocks/`）、生物和人物带着的贴图归它们管，整批导出会跳过。两处画得不一样，`check` 报错。
- 改了方块贴图，由它拼出来的方块图标如果已经有自己的原件，要一起改。
