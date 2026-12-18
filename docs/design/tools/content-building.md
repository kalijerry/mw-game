# 工具与辅助 · 内容清单 · 建造、装饰与家具

**状态**　提案，待维护者确认。关联 Issue #165。

本文件列出建造工具、蓝图、方块变体、框架、装饰与家具、门、桥与栈道、走道、灯具与地面标线。对应篇目：`drawbridge`、`area-builder`、`builder-wand`、`blueprint-projection`、`block-variants`、`frame-blocks`、`shape-cutting`、`micro-tiles`、`display-furniture`、`animated-doors`、`catwalks`、`floodlights`、`floor-markings`。

**ID 约定**　`base:` 加小写下划线。外观是方块的属性而不是独立物品，外观值用 `base:look_方块_风格` 记录，只出现在“外观属性值”节，计入数据条目，不计入物品数。`{轴}` 展开轴见总览。

**档位含义**　建造器与灯具的档位是设备能级。装饰类用 `t0` 表示手工即可，`t1` 表示一级产线后才能批量生产。

## 建造工具（10 条）

| id | 名称 | 档位 | 一句话作用 | 来源篇 |
| --- | --- | --- | --- | --- |
| `base:wand_{wood,copper,steel}` | {木/铜/钢}延展杖 | t0/t1/t3 | 一次放置 9 / 25 / 64 块，四向相连、同种方块；消耗手中方块，不耗耐久 | `builder-wand` |
| `base:area_builder_{t1,t2,t3}` | 区域建造器 {一/二/三}级 | t1–t3 | 填充、清除、替换、复制、粘贴；区域上限 16 / 32 / 64 立方，每秒 20 / 80 / 320 块；三级产线后才解锁 | `area-builder` |
| `base:blueprint_sheet` | 空白蓝图 | t0 | 记录尺寸、方块表、每格编号与可选机器配置的文本蓝图 | `blueprint-projection` |
| `base:blueprint_scanner` | 蓝图扫描器 | t1 | 把选区保存成蓝图，带格式版本 | `blueprint-projection` |
| `base:projection_marker` | 投影标记 | t1 | 世界中的标记物，随存档保存，队伍共享；显示全部/当前层/仅错误 | `blueprint-projection` |
| `base:chisel` | 雕刻刀 | t0 | 滚轮切换外观，右键已放置方块改变外观，不耗材料与耐久 | `block-variants` |

## 伸缩臂与信号（6 条）

| id | 名称 | 档位 | 一句话作用 | 来源篇 |
| --- | --- | --- | --- | --- |
| `base:bridge_arm` | 伸缩臂 | t1 | 内置 1 格最多 64 块，每 250 毫秒放出或收回 1 格，只收回自己放出的方块 | `drawbridge` |
| `base:ignition_port` | 点火口 | t1 | 收到信号放出 5 秒火焰，不耗燃料 | `drawbridge` |
| `base:lever` | 拉杆 | t0 | 持续信号开关（补充：伸缩臂与门需要信号源） | `drawbridge`、`animated-doors` |
| `base:button` | 按钮 | t0 | 短脉冲信号（补充） | `animated-doors` |
| `base:pressure_plate_{wood,steel}` | {木/钢}压力板 | t0/t2 | 踩上触发信号，钢板只识别玩家（补充） | `animated-doors` |

## 基础建材与框架（13 条）

| id | 名称 | 档位 | 一句话作用 | 来源篇 |
| --- | --- | --- | --- | --- |
| `base:concrete` | 混凝土 | t1 | 新增的无色基础建材，作为外观系统的一个底（补充） | `block-variants` |
| `base:brick` | 砖 | t0 | 新增的黏土砖块，作为外观系统的一个底（补充） | `block-variants` |
| `base:frame_{slope,inner_corner,outer_corner,slab,stair}` | 框架 斜坡/内角/外角/半砖/楼梯 | t0 | 形状方块，物理属性取贴上的方块；挖下后返还框架与贴面各 1 个 | `frame-blocks` |
| `base:saw_bench` | 锯台（扩展） | t2 | 切出圆柱、拱、八角形状；首版不做 | `shape-cutting` |
| `base:shape_{cylinder_half,arch,octagon}` | 形状 半圆柱/拱/八角（扩展） | t2 | 锯台产物，1 块切出 2 个半圆柱，向下取整 | `shape-cutting` |
| `base:micro_chisel` | 微刀（扩展） | t3 | 把方块细分为 4×4×4 微格；需先有存档与渲染的决策记录 | `micro-tiles` |
| `base:micro_tile` | 微型方块（扩展） | t3 | 同材质小格合并存储 | `micro-tiles` |

## 外观属性值（数据条目）（39 条）

每个基础方块 4 至 8 种外观；挖下后回到基础方块。已登记的基础方块 stone、planks、glass、log、basalt 沿用原标识。

| id | 名称 | 档位 | 一句话作用 | 来源篇 |
| --- | --- | --- | --- | --- |
| `base:look_stone_{brick,cobble,smooth,tile,chiseled,mossy,cracked,pillar}` | 石头外观 | — | 8 种 | `block-variants` |
| `base:look_planks_{board,parquet,herringbone,crate,lattice,weathered}` | 木板外观 | — | 6 种 | `block-variants` |
| `base:look_basalt_{polished,brick,tile,column,rough,ribbed}` | 玄武岩外观 | — | 6 种 | `block-variants` |
| `base:look_glass_{framed,tinted,pane,frosted}` | 玻璃外观 | — | 4 种 | `block-variants` |
| `base:look_log_{bark,stripped,ringed,beam}` | 原木外观 | — | 4 种 | `block-variants` |
| `base:look_concrete_{smooth,panel,grooved,hazard,riveted,tiled}` | 混凝土外观 | — | 6 种 | `block-variants` |
| `base:look_brick_{red,plain,herringbone,glazed,arched}` | 砖外观 | — | 5 种 | `block-variants` |

## 展示与家具（25 条）

家具外观按材质，用上面的外观规则，不单列材质变体。

| id | 名称 | 档位 | 一句话作用 | 来源篇 |
| --- | --- | --- | --- | --- |
| `base:display_rack` | 展示架 | t0 | 4 格容器，物品显示在架上，可被物流抽取 | `display-furniture` |
| `base:tool_rack` | 工具架 | t0 | 挂 4 件工具或武器，右键快速取放 | `display-furniture` |
| `base:notice_board` | 告示板 | t0 | 多行文字；I2 起可绑定一台设备显示状态摘要 | `display-furniture` |
| `base:table` | 桌子 | t0 | 装饰，台面可放小物件（补充） | `display-furniture` |
| `base:chair` | 椅子 | t0 | 可坐下，不改变重生点（补充） | `display-furniture` |
| `base:stool` | 凳子 | t0 | 矮座（补充） | `display-furniture` |
| `base:shelf` | 书架 | t0 | 开放层架，装饰，可放书与小物件（补充） | `display-furniture` |
| `base:cabinet` | 柜子 | t0 | 9 格容器，可上锁（补充） | `display-furniture` |
| `base:planter` | 花盆 | t0 | 装饰，种植观赏植物（补充） | `display-furniture` |
| `base:carpet_{color8}` | {色}地毯 | t0 | 8 色，不影响碰撞（补充） | `display-furniture` |
| `base:banner_{color8}` | {色}旗帜 | t0 | 8 色，挂墙装饰，可配图案（补充） | `display-furniture` |

## 门、桥与栈道（10 条）

门的开合是离散状态，规则层即时切换碰撞，动画只在客户端播放。

| id | 名称 | 档位 | 一句话作用 | 来源篇 |
| --- | --- | --- | --- | --- |
| `base:door_{wood,steel}` | {木/钢}门 | t0/t2 | 普通单扇门；钢门需信号或钥匙（补充） | `animated-doors` |
| `base:hatch_{wood,steel}` | {木/钢}活板门 | t0/t2 | 地面或墙面的活板（补充） | `animated-doors` |
| `base:door_sliding` | 推拉门 | t1 | 离散开关，门内有实体则不关并提示受阻 | `animated-doors` |
| `base:door_shutter` | 卷帘门 | t1 | 宽门，卷帘动画仅客户端 | `animated-doors` |
| `base:gate_segment` | 大门模块 | t1 | 拼成宽 2 至 8、高 2 至 6 的大门，整体作为一个结构 | `animated-doors` |
| `base:gate_controller` | 大门控制器 | t1 | 检测门框并统一开合 | `animated-doors` |
| `base:boardwalk_plank` | 栈道板 | t0 | 贴崖壁的木栈道，不加移速（补充） | `catwalks` |
| `base:rope_bridge` | 绳桥 | t0 | 由绳与木板组成的悬索桥，可踩可摇晃（补充） | `catwalks` |

## 走道、护栏与梯架（12 条）

网格走道薄板高度四分之一格，下方可放管线与线缆，可透视下方。不提供移速加成。

| id | 名称 | 档位 | 一句话作用 | 来源篇 |
| --- | --- | --- | --- | --- |
| `base:catwalk_{iron,steel,titanium}` | {铁/钢/钛}网格走道 | t1/t3/t4 | 薄板方块 | `catwalks` |
| `base:catwalk_rail_{iron,steel,titanium}` | {铁/钢/钛}护栏 | t1/t3/t4 | 按相邻走道自动连接，扳手可切单边 | `catwalks` |
| `base:catwalk_ladder_{iron,steel,titanium}` | {铁/钢/钛}梯架 | t1/t3/t4 | 可和走道相连的梯子 | `catwalks` |
| `base:catwalk_stair_{iron,steel,titanium}` | {铁/钢/钛}走道楼梯 | t1/t3/t4 | 连接上下层走道（补充） | `catwalks` |

## 灯具（9 条）

光照写入区块光照层，不放隐形方块，断电即移除。敌对生物只在亮度不超过 3 的方块上生成。

| id | 名称 | 档位 | 一句话作用 | 来源篇 |
| --- | --- | --- | --- | --- |
| `base:torch` | 火把（已有） | t0 | 点光源，无需供电 | `night-darkness` |
| `base:lantern` | 提灯 | t0 | 可放置、可手持的点光源（补充） | `night-darkness` |
| `base:lens` | 镜片 | t1 | 探照灯、守卫塔的光学部件，由玻璃磨制 | `floodlights`、`base-turrets` |
| `base:lamp_bulb` | 灯泡 | t1 | 吸顶灯、壁灯、路灯的发光部件 | `floodlights` |
| `base:ceiling_lamp` | 吸顶灯 | t1 | 每秒耗 1 能量，亮度 15 的点光源 | `floodlights` |
| `base:wall_lamp` | 壁灯 | t1 | 贴墙点光源，耗电同吸顶灯（补充） | `floodlights` |
| `base:lamp_post` | 路灯 | t1 | 室外立柱灯（补充） | `floodlights` |
| `base:strip_light` | 灯带 | t1 | 沿走道和管线铺设的线状光源（补充） | `floodlights` |
| `base:floodlight` | 探照灯 | t2 | 每秒耗 5 能量，沿朝向照亮 32 格长、3×3 截面 | `floodlights` |

## 地面标线（23 条）

贴花是方块面的属性，挖掉方块即消失，不返还涂料；首版不做自由文字。

| id | 名称 | 档位 | 一句话作用 | 来源篇 |
| --- | --- | --- | --- | --- |
| `base:spray_can` | 喷涂罐 | t1 | 画贴花，每次耗 1 点涂料 | `floor-markings` |
| `base:paint_{color8}` | {色}涂料 | t1 | 8 色，一级产线可生产 | `floor-markings` |
| `base:decal_{line,corner,arrow,hatch}` | 贴花 直线/转角/箭头/斜纹 | — | 数据条目：贴花图案 | `floor-markings` |
| `base:decal_digit_{0,1,2,3,4,5,6,7,8,9}` | 贴花数字 0 至 9 | — | 数据条目：数字贴花 | `floor-markings` |

## 隐含项与交界

1. 门锁与钥匙若要做，归 `claims-and-homes.md` 的权限规则，这里只留钢门的信号开启。
2. 信号源（拉杆、按钮、压力板）与线缆网络的交界留给电力与逻辑类，这里只放最简单的三件，保证伸缩臂和门能独立使用。
3. 扩展项（锯台、形状、微刀、微型方块）按设计稿首版不做，只占条目，不进首版数量。
4. 混凝土、砖是新增基础建材，若材料类已有同名标识应合并。
