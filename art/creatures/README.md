# 生物和人物

原件放这里：生物在 `art/creatures/`，人物在 `art/players/`，一个造型一个文件，文件名就是造型名。

    python3 -B tools/entity_model.py export fowl smith   # 打开现有造型改，要 Pillow
    python3 -B tools/entity_model.py check art/creatures/fowl.bbmodel
    python3 -B tools/gen_default_pack.py

只提交改过的文件。

- **大小**：16 单位 = 1 格，脚踩在原点，正面朝北。
- **能改**：长方体部件的增删、大小、位置；贴图（16×16）；骨骼组的轴点（关节在哪）。
- **不能改**：部件转角度、圆柱和别的网格形状、动画。走路、趴下、挨打这些动作由游戏给，部件放在哪个骨骼组里就跟着哪块动。
- **骨骼组**：名字是固定的（`head`、`leg_fl`、`fore_r` 等），别改名。新部件要拖进某个骨骼组。
- **贴图名**：按用途固定（生物 `coat` `under` `trim` `dark` `accent` `eye`，人物有 `face` `skin` `hair` 等），直接在上面画。只有画过的贴图会换掉脚本画的。游戏把整张铺到每一面，不读 UV。
- 野生动物平时共用一套色板，改了某一种的贴图只影响这一种。
- 坐骑是奶牛加一套鞍具：`mount.bbmodel` 里锁住的部件是奶牛的，改它请改 `dairy`；贴图两边共用。
- 名字里的标记：`[glow]` 自发光；`[pivot]` 这个部件绕自己的原点摆动；`[base]` 只作参照；`[uv …]` 只取贴图的一块。
- 新增一个种类要先由程序登记，这里只能改已有的。衣橱里的衣物还不能转。
