# art/：美术原稿

**看有什么、拿文件改**：美术总目录列出所有模型和贴图，带小图和中文名，能搜索，点一项就下载工程文件。它每小时更新一次（美术文件没变就跳过），急着看可以手动运行“美术总目录”工作流：仓库 Actions 页的“美术总目录”运行记录里下载 `art-catalog` 附件，解压后打开 `index.html`（开了 Pages 时直接开网页）。

**怎么画由画师自己决定**，风格指南只是参考。工具只拦读不了的画法和名字，其余最多给个提示；素材必须自己画，不用别人的。

**约定：贴图和模型统一用这个建模软件做。** 新做和重做的内容以 `.bbmodel` 为原件；没人改过的旧造型仍由脚本生成，不用重做；还转不了的种类（见下）暂时照旧交。评审样品直接发 `.bbmodel`，不用为此编译游戏出图。

这里放建模软件的工程文件（`.bbmodel`）和以后的手绘原图。`assets/packs/default/` 是游戏读的成品，由脚本从原稿生成，不手改。

**画师只需提交 `art/` 里的原件**，不用跑生成脚本，也不要提交 `assets/packs`。游戏成品由维护方每天在 02:00 UTC 打滚动版之前开同步 PR 生成（`python3 -B tools/sync_art.py --changed`，只跑改动波及的步骤；`--check` 整个试生成，列出还没同步的文件），当天交得晚的进下一天的版本。下文的生成命令只用于想在本机游戏里先看效果时。

两种建模软件都能用，原件都是同一个 `.bbmodel`：用 Blender 的画师装插件后直接打开和保存它，见 [tools/blender/README.md](../tools/blender/README.md)。

目录按类别分：`machines/`、`ships/`、`blocks/`、`creatures/`、`players/`、`buildings/`，有稿子时再建。目前能自动进游戏的是**机器造型格式**的东西（机器，以及按同一格式画的军舰等大件）、普通方块（见下面“方块”）、多方块建筑（见“多方块建筑”）和生物、人物（见“生物和人物”）。

## 打开现有造型改

    python3 -B tools/rig_model.py export <造型名>        # 写到 art/machines/<造型名>.bbmodel，要 Pillow

改完留在 `art/` 里（不改的删掉，别提交），同名文件会顶替脚本画的造型，方块和占格不变。然后：

    python3 -B tools/rig_model.py check art/machines/<造型名>.bbmodel
    python3 -B tools/gen_bodies.py
    python3 -B tools/gen_default_pack.py

## 机器中远档低模覆盖

默认情况下，中远两档由引擎自动简化；如需手做覆盖，在 `art/machines/` 或 `art/ships/` 放 `<造型名>_lod_mid.bbmodel` 或 `<造型名>_lod_far.bbmodel`（与精细模型同名加后缀，画风不设限制）：

    python3 -B tools/rig_model.py export <造型名> --lod mid   # 导出自动简化结果作起点
    python3 -B tools/rig_model.py export <造型名> --lod far
    python3 -B tools/rig_model.py check art/machines/<造型名>_lod_far.bbmodel
    python3 -B tools/gen_default_pack.py

- 只覆盖中档或远档其一时，另一档继续用自动简化结果；两份都放时分别替换中档和远档（中档影子也优先用远档低模）。
- 可选使用展开图（名字不以 `rig_` 开头）；低模展开图按 `<造型名>_lod_mid` / `<造型名>_lod_far` 独立拼图，不与精细模型冲突。
- `check` 会校验低模非空、各可见状态（`run`、`idle`、`fault`）不空、以及外框相对精细模型偏差不超过约定值（中档 4 单位、远档 8 单位）。
- 低模不改变碰撞与占格，本机预览只需跑 `gen_default_pack.py`，不必跑 `gen_bodies.py`。

## 新做一个造型

用“通用模型”（不是只能画方块物品的那几种），软件版本 5.0 以上。在文件旁边放同名的 `<造型名>.json`：

    {"blocks": ["方块名"], "size": [3, 2, 2]}

`size` 是占地格数（东西、上下、南北），不写就按静止部件推。`slot`（料露在哪）、`voice`（声音）可选。方块本身要另由程序登记。

## 画法

- 1 格 = 16 单位。**原点是占地的西、下、北角**，模型画在 X、Z 为正的那一象限，正面朝北。
- 部件用长方体；圆柱、圆筒用圆柱网格（顶面和底面与某根轴垂直的正棱柱）。圆柱可以整根拉宽、拉高、拉扁；单独拖顶点、歪着拉和别的网格形状进不了游戏。
- 一个部件或一根圆柱只能绕一根轴转角度；组本身不能转。
- 贴图有两种画法，按贴图名区分，同一台机器可以混用：
  - **展开图（自己画整台机器）**：名字不以 `rig_` 开头的贴图。游戏按软件里每个面的 UV 取样，画成什么样就是什么样。建议 16 像素对 1 格（UV 一个单位对模型一个单位）；画得更密的，玩家选 32 或 64 档时能看到。贴图要内嵌在工程文件里，文件名只用小写英文数字下划线。样例：[unwrap_sample.bbmodel](../docs/design/art/samples/unwrap/unwrap_sample.bbmodel)。
  - **现成材质（一面一种）**：名字以 `rig_` 开头。游戏自己把它铺到面上，**不读 UV**。优先用现有的；新材质 16×16，外圈一像素是边框（左上亮、右下暗）。
- 展开图拼成整块贴图放在单独的图集里，不占方块贴图层，画多少台、画多少面都不用算层数。`check` 会报这台拼成几张整块贴图；相同的面指到同一块 UV 仍能省显存。玩家显存不够时游戏会把手画贴图整体缩小并提示。展开图只有颜色，没有材质图（不反光、不凹凸）。
- 动画：加在组上。转、移动、整体缩放三种；一层组只绕一根轴，要两根轴就套两层组。不同周期的动作分到不同长度的动画里。缓动用平滑插值，关键帧只填数字。

## 名字里的标记（机器）

写在部件或组的名字里，带方括号：

| 标记 | 写在 | 意思 |
| --- | --- | --- |
| `[glow]` | 部件 | 自发光 |
| `[climb]` | 部件 | 能爬（梯子） |
| `[trim]` | 部件 | 纯装饰，不挡人 |
| `[run]` `[idle]` `[fault]` | 组 | 只在运行、停机、故障时出现 |
| `[always]` | 组 | 停机时也照常动 |
| `[phase 0.5]` | 组 | 动画错开 0.5 秒开始 |

## 方块

    python3 -B tools/block_model.py export <方块名>…   # 写到 art/blocks/，要 Pillow
    python3 -B tools/block_model.py check
    python3 -B tools/gen_default_pack.py

导出的 `<方块名>.json` 要和工程文件放在一起，别改。

- **直接在软件里往方块上画**。原件是游戏默认的 16 像素那张（原本就两倍宽的叶簇、草片照旧两倍宽）。32、64 有单独画法的贴图另有 `<贴图名>@32`、`@64` 两张：没画过它们的话，那两档跟着你画的 16 走。
- 只有画过的贴图会换掉脚本画的。很多贴图是好多方块共用的（`check` 会说有几个在用）；只想改一个，就新建一张另起名字的贴图，贴到它的面上。
- 立体方块可以加减、移动盒子（0 到 16，按 0.5 对齐，最多 32 个，不能转角度）。盒子就是碰撞，改了形状要告诉程序侧重写碰撞清单。
- 草顶和树叶这类随地域变色的贴图画灰度图。水、岩浆的动画和模板拼出来的管线形状改不了，只能换贴图。

## 多方块建筑

建筑和厂房的原件也可以是 `.bbmodel`，放 `art/buildings/`，文件名和清单同名。一格方块 = 16 单位，一个长方体可以盖住很多格。

    python3 -B tools/blueprint_model.py export <清单名>                 # 写到 art/buildings/<清单名>.bbmodel
    python3 -B tools/blueprint_model.py import art/buildings/<名>.bbmodel  # 改完写回清单

`check` 只检查画法。画的时候：

- 只用长方体，不转角度、不膨胀。角落在整格上（软件里把移动和缩放的步长设成 16）。
- **贴什么材质就是什么方块**。要换方块就换材质；一个长方体只能贴一种。没贴材质时看名字。
- 组就是清单里的分层（如 `ports`、`machine`），只分一层。同一组里两个长方体不能叠；后面的组可以盖住前面的。
- 名叫 `air` 的是挖空用的格子，默认藏起来。
- 设备位置、镜头这类记录不在模型里，导回时清单里原来的照旧保留。
- 只提交改过的建筑。生成脚本再跑时，同名模型的格子优先于脚本。


## 生物和人物

    python3 -B tools/entity_model.py export <名字>…   # 写到 art/creatures/、art/players/，要 Pillow
    python3 -B tools/entity_model.py check <文件>
    python3 -B tools/gen_default_pack.py

能改什么、不能改什么见 [creatures/README.md](creatures/README.md)。

## 手里拿的东西

弓、弩、箭、剑、镐、斧、铲、锄、锤、矛这十样能改。背包里的平面图标另算，照旧交 PNG。

    python3 -B tools/held_model.py export <名字>   # 写到 art/items/<名字>.bbmodel，要 Pillow
    # 在建模软件里改，保存
    python3 -B tools/held_model.py apply           # 转进游戏，再编译

名字是 `bow crossbow arrow sword pickaxe axe shovel hoe hammer spear`。改过的工程文件和转出来的数据（`client/src/voxel/held/gear/models/`）一起提交；没改的别提交。

- 原点是手握的那一点，Y 向上，正面（离开拿东西的人）是软件里的南，1 格 = 16。
- 只能用长方体，组可以转角度。贴图只能用导出时带的那几种（`held_*`），游戏不读 UV；刃口和箭头那张按材质档自动换，所以一把剑改一次，木剑到钢剑一起变。
- 弓和弩：`draw` 动画是拉弓，第 0 秒松手、第 1 秒拉满，每个组只放首尾两个旋转关键帧。
- 名字带 `[tip]`、`[nock]`、`[bolt]`、`[off_hand]` 的小方块是定位点，不会画出来：弓弦从两个 `[tip]` 拉到 `[nock]`（放在拉满时的位置），`[bolt]` 是弩矢在拉满时的尾端，`[off_hand]` 是另一只手扶的地方。弓弦和弓弩上搭的箭由游戏自己画，箭用 `arrow` 这个造型；射出去在飞的箭不归这里改。
