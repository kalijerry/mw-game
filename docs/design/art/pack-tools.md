# 材质包工具的模块边界

**状态**　已实现，关联任务 #175。供多人或多个工具并行开发时划分责任，每个模块可单独改写或交给别人。

## 分辨率

- 默认包带三档贴图。`python3 -B tools/gen_default_pack.py` 一次写齐：包目录本身是 16 像素的整套，`sizes/32`、`sizes/64` 只放方块和物品贴图；玩家默认用 32，设置里可换。改了任何贴图或方块，都要跑这一条再跑 `gen_modern_pack.py`，三档一起提交。
- 加 `--size 32`（或 64）则只生成那一档的完整包，写到指定目录，`pack.json` 的 `tile_size` 随之变化，`gui.json` 的 `scale` 相应缩小（32 像素为 1，64 像素为 0.5）。
- **原生绘制**（任意尺寸）：机器、线缆、管道。它们在 16 格“设计坐标”上画，由画布按目标尺寸光栅化。
- **大尺寸重画**：`pack_fine` 汇总 32 和 64 像素的方块贴图。地形、木材、砖石、箱子、熔炉等有自己的大尺寸画法（`pack_fine_terrain`、`pack_fine_masonry`、`pack_fine_props`、`pack_fine_plates`、`pack_fine_trees`），构图和配色照 16 像素的小图。用砖、石板、金属板等花纹的方块表只写花纹名，`pack_patterns.pattern_kit(size)` 按尺寸给出对应画法。
- **照小图加细**：没有大尺寸画法的贴图、手绘原稿、物品图标和人物皮肤，由 `pack_fine_detail.refine` 保留形状和配色，按材质（木、金属、石、布等）加上更细的像素。材质在 `pack_fine.MATERIALS` 里按名字指定。灯和火焰只放大。
- 32 和 64 仍是像素画：颜色取自色带的几档，不做平滑。`tools/test_pack_sizes.py` 检查方块贴图没有只放大的（灯、火焰和小标志除外）、平均颜色不偏离 16 像素版。改画的材质包（`generate` 传了 `repaint`）不走这两步。

## 模块与允许的依赖

| 模块 | 职责 | 允许引用 |
| --- | --- | --- |
| `pack_palette` | 色带、确定性噪声、保存、整数放大 | 无 |
| `pack_fine` | 32、64 像素方块贴图的汇总，每张贴图、图标和皮肤用哪种材质加细 | 各 `pack_fine_*`、block_rigs、building_blocks、glass、groves、palette |
| `pack_fine_detail` | 照小图加细：保留形状和配色，按材质加像素 | fine_terrain、palette |
| `pack_fine_terrain` | 大尺寸的地形、木材、树叶、矿石，以及共用的噪声和碎片 | palette、terrain |
| `pack_fine_masonry` | 大尺寸的砖、石板、金属板、玻璃等花纹 | fine_terrain、masonry、palette |
| `pack_fine_props`、`pack_fine_trees`、`pack_fine_plates` | 大尺寸的箱子熔炉等设备、群系树木、机器造型用的铁板 | 见 `test_pack_deps.py` |
| `pack_patterns` | 按尺寸给出一套同名花纹 | fine_masonry、masonry、terrain、palette |
| `pack_canvas` | 设计坐标画布：矩形、线、多边形、渐变、辉光 | 无 |
| `pack_font` | 位图字体图集 | 无 |
| `pack_compose` | 材料色带推导与图层组合、批量烘焙 | 无 |
| `pack_terrain` | 地形、矿石、木材贴图 | palette |
| `pack_surface` | 外壳、玻璃屏、指示灯与高清收尾（拉丝、扫描线、反光） | palette、canvas |
| `pack_machines` | 机器正面图案（原生任意尺寸） | palette、surface |
| `pack_icon_kit` | 物品图标形体（锭、桶、镐、齿轮等，原生任意尺寸） | palette、canvas |
| `pack_tubes` | 线缆与管道八档（原生任意尺寸） | palette、canvas |
| `pack_gui` | 界面皮肤与 `gui.json` 内容（原生任意尺寸） | palette、canvas |
| `pack_templates` | 组合纹理的索引模板 | palette |
| `pack_iso` | 由方块贴图合成等距小方块图标 | palette |
| `pack_icons_survival` | 生存与背包物品图标 | palette、iso |
| `pack_surface_kinds` | 材质图的做法：岩石、砖缝、金属、灯、机器屏幕等 | palette |
| `pack_tech_surfaces` | 机器外壳的材质图，按形体直接画 | glyphs、palette |
| `pack_surface_rules` | 每张方块贴图用哪种材质 | surface_kinds、tech_surfaces |
| `pack_surfaces` | 写出材质图，给有屏幕的方块写 `emission` | palette、surface_rules、tech_blocks |
| `pack_items` | 物品图标总表 | palette、iso、icons_survival |
| `pack_item_rules` | 成族物品的规则表：名字对应外形、颜色、符号 | `pack_item_rules_wide` |
| `pack_item_rules_wide` | 规则表末尾按整族匹配的宽规则 | 无 |
| `pack_rule_files` | 读 `tools/pack_rules/` 里按主题分文件的规则 | 无 |
| `pack_item_forms`、`pack_item_forms_soft` | 成族物品的外形（硬质零件、容器与软质物品） | palette |
| `pack_item_looks` | 按规则表画出图标 | item_rules、item_forms、icon_kit、glyphs、food |
| `pack_extra` | 其余方块贴图与管线贴图总表 | palette、terrain、machines、tubes |
| `pack_manifest` | 全部 JSON 清单 | palette、gui、templates、tubes |
| `gen_default_pack` | 入口：串起以上模块写出整个包 | 以上各模块 |
| `gen_modern_pack` | 入口：写出写实版和浮雕版两个贴图层 | hd、hd_chunky、hd_materials |
| `pack_hd` | 把像素贴图长成 256，颜色逐块不变 | hd_detail、hd_height、hd_sward |
| `pack_hd_height` / `pack_hd_chunky` | 写实版和浮雕版各自的高度图 | hd_chunky 用 real_kit |
| `pack_hd_materials` | 贴图名到材质的对照表 | 无 |
| `check_pack` | 校验任意包目录 | 无（只读文件） |

`tools/test_pack.py` 的边界测试读取每个模块的引用，超出此表就失败，所以表和代码必须一起改。

## 约定

- 绘制模块只返回图像（`PIL.Image`），不写文件；写文件和命名只在 `gen_default_pack` 与 `pack_manifest`。
- 贴图名称是模块之间唯一的接口：方块条目引用贴图名，校验器核对文件存在。新增贴图要同时登记在清单里。
- 每个手写源文件不超过 300 行、24 KiB（仓库统一规则）。

## 提交一批手绘物品图标

默认包里的图是生成结果，只换 PNG 会被下次生成盖回去，“材质包一致性”检查也过不了。每批图标的 PR 要做：

1. 把图放进 `assets/packs/default/textures/item/`。
2. 新增 `tools/pack_handdrawn_items_<PR 或批次号>.txt`，一行一个图标名（不带 `.png`）。每批单独一个文件，不改别人的。
3. 在仓库根目录依次运行 `tools/gen_default_pack.py`、`tools/gen_modern_pack.py`，把它们改到的文件一起提交。有些图标是照抄别的图，会跟着变。

## 图标的 32 像素重画

`tools/pack_icons32.py` 按“名字里的词 + 和代表图标同一剪影”认出图标，用手工画法代替脚本加细，颜色取自 16 像素原稿。新增一种造型就在 `pack_icons32_*.py` 里写一个画法，再往 `FORMS` 加一项。64 像素放大这里的图。
