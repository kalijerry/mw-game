# 工具与辅助 · 详细内容清单（总览）

**状态**　提案，待维护者确认。关联 Issue #165。

本目录 48 篇设计稿只写了机制，没有逐项列出需要做出来的内容。这份清单把每篇涉及的工具、武器、防具、背包、饰品、改装件、建造工具、方块变体、装饰与家具、门桥栈道、灯具、功能方块、小物件、地图导航物品、奖励、奖杯、生物与材料部件逐条登记，并补上设计稿隐含但漏写的必需内容（每档变体、各材料的工具头与握柄、信号开关、灯泡镜片等）。条目全部使用本项目自己的名称，不要求与任何参考内容一一对应。

清单分为 6 个子文件，本文件只放约定、索引、汇总与待补事项。

## ID 与档位约定

1. 标识为 `base:` 加小写下划线，全局唯一。`assets/packs/default/blocks.json` 已登记的标识原样沿用，并在名称后标“（已有）”。
2. 档位后缀沿用 `_t0` 至 `_t9`，同一系列物品的档位写在后缀里；单件物品的档位只写在“档位”列。
3. `t0` 为手工与原始（无需供电），`t1` 至 `t9` 对应 0004 的能级。本类条目大多落在 `t0` 至 `t6`，更高档由材料与设备类扩展。阶段标注 G0 至 G4、I1 至 I5 见基础沙盒提案与 0004。
4. 表中 `{轴}` 表示展开：名称与标识按轴取值逐条生成。`{a,b,c}` 是字面取值列表。数量汇总按展开后的条目计。
5. “数据条目”不是物品：包括材料声明、特性、外观属性值、贴花、章节、掉落表、权限档、界面功能标识。它们要登记标识，但不进存储与物流。
6. 标“补充”的条目是设计稿隐含但没写明的必需内容，需维护者确认。标“扩展”的条目设计稿明确首版不做，单列在汇总中。

## 展开轴

| 轴 | 取值 | 个数 |
| --- | --- | ---: |
| `mat`（工具材料） | `wood`、`flint`、`bone`、`bronze`、`iron`、`steel`、`nickel_steel`、`titanium`、`tungsten` | 9 |
| `hmat`（握柄材料（无燧石）） | `wood`、`bone`、`bronze`、`iron`、`steel`、`nickel_steel`、`titanium`、`tungsten` | 8 |
| `shape`（刃部形状） | `pickaxe`、`axe`、`shovel`、`hammer`、`knife`、`sword`、`spear` | 7 |
| `part`（部件种类（形状加握柄与箍件）） | `pickaxe`、`axe`、`shovel`、`hammer`、`knife`、`sword`、`spear`、`handle`、`binding` | 9 |
| `slot4`（护甲部位） | `head`、`chest`、`legs`、`feet` | 4 |
| `amat`（护甲材料） | `leather`、`bronze`、`steel`、`titanium` | 4 |
| `color8`（涂料与织物颜色） | `white`、`black`、`red`、`orange`、`yellow`、`green`、`blue`、`purple` | 8 |

## 子文件索引

| 文件 | 范围 | 物品类 | 扩展项 | 数据条目 | 合计 |
| --- | --- | ---: | ---: | ---: | ---: |
| `content-equipment.md` | 手持工具、部件、武器与改装 | 125 | 0 | 18 | 143 |
| `content-wear.md` | 护甲、盾牌、动力服、背包、饰品 | 70 | 0 | 5 | 75 |
| `content-building.md` | 建造工具、方块变体、装饰家具、门桥走道、灯具、标线 | 88 | 6 | 53 | 147 |
| `content-utility.md` | 便利方块、小物件、地图导航、查询界面 | 13 | 0 | 17 | 30 |
| `content-guide.md` | 任务、指南、奖励袋、兑换、奖杯、宝库 | 29 | 0 | 33 | 62 |
| `content-mobs.md` | 生物、变种、精英、守护、炮台、掉落 | 39 | 0 | 14 | 53 |
| 合计 | | 364 | 6 | 140 | 510 |

## 48 篇与子文件的对应

| 篇目 | 出现的子文件 |
| --- | --- |
| `accessory-slots` | `content-wear.md` |
| `accessory-trinkets` | `content-wear.md` |
| `animated-doors` | `content-building.md` |
| `area-builder` | `content-building.md` |
| `backpacks` | `content-utility.md`、`content-wear.md` |
| `base-turrets` | `content-building.md`、`content-mobs.md` |
| `block-variants` | `content-building.md` |
| `blueprint-projection` | `content-building.md` |
| `builder-wand` | `content-building.md` |
| `catwalks` | `content-building.md` |
| `claims-and-homes` | `content-utility.md` |
| `coin-exchange` | `content-guide.md` |
| `display-furniture` | `content-building.md` |
| `drawbridge` | `content-building.md` |
| `dual-wield-combat` | `content-equipment.md`、`content-wear.md` |
| `elite-mobs` | `content-mobs.md` |
| `expedition-pack` | `content-equipment.md`、`content-wear.md` |
| `field-bedroll` | `content-wear.md` |
| `find-item` | `content-utility.md` |
| `floodlights` | `content-building.md`、`content-utility.md` |
| `floor-markings` | `content-building.md` |
| `frame-blocks` | `content-building.md`、`content-equipment.md` |
| `guide-pages` | `content-guide.md` |
| `hostile-fauna` | `content-mobs.md` |
| `inventory-sorting` | `content-utility.md` |
| `look-at-info` | `content-utility.md` |
| `map-waypoints` | `content-utility.md`、`content-wear.md` |
| `micro-tiles` | `content-building.md` |
| `misc-gadgets` | `content-utility.md` |
| `mob-variants` | `content-mobs.md` |
| `modular-armor` | `content-wear.md` |
| `modular-tools` | `content-equipment.md` |
| `neutral-anger` | `content-mobs.md` |
| `night-darkness` | `content-building.md`、`content-equipment.md`、`content-mobs.md`、`content-utility.md`、`content-wear.md` |
| `offhand-slot` | `content-wear.md` |
| `powered-suit` | `content-wear.md` |
| `process-diagrams` | `content-utility.md` |
| `puzzle-vaults` | `content-guide.md` |
| `quest-guidance` | `content-guide.md` |
| `recipe-lookup` | `content-utility.md` |
| `reward-bags` | `content-guide.md` |
| `shape-cutting` | `content-building.md` |
| `tool-extra-slots` | `content-equipment.md` |
| `tool-mastery` | `content-equipment.md` |
| `tool-material-traits` | `content-equipment.md` |
| `trophies` | `content-guide.md` |
| `utility-blocks` | `content-utility.md` |

## 数量汇总

- 物品、方块与设备条目：364（含展开）。
- 扩展项（首版不做）：6。
- 数据条目：140。
- 总计：510。
- 生成物条目：每种生物一个，按 `base:spawn_` 规则派生，不计入上面的总数。
- 其中沿用已有标识 4 个（`base:workbench`、`base:torch`、`base:chest`、`base:warehouse`），其余均为新增。

## 待补与其他类交界

1. **材料与资源**：锭、粉、液体、矿石与矿床探测归材料与矿床类。这里只登记由它们做出的部件和工具材料声明。皮革、布、绳、合成布、钢丝网、扣件、铜罐为工具类需要的普通材料，若材料类已有同名标识需合并，以先合入的为准。
2. **线缆、总线与物流**：联网存储终端、线缆、管道在物流与工业类。本类的查找、区域建造器取料与兑换机只读它们。
3. **电力与信号**：拉杆、按钮、压力板只是最简单的信号源，复杂逻辑与线缆信号留给电力类。动力服的电池与充电依赖发电与储能。
4. **世界生成**：谜题宝库、守护区域与精英刷新规则归世界类，这里只登记标识。
5. **未覆盖的玩家需求**：交通工具与远行运输（`expedition-pack` 与 `utility-blocks` 提到交给运输类）、钥匙与门锁、更多家具与装饰色板，都可在后续扩展。
6. **补充项汇总**：剑、矛、弓与箭，拾取与照明改装件，水下呼吸，饰品的项链与护符，信号开关，基础建材混凝土与砖，家具、地毯与旗帜，走道楼梯，灯具补全（提灯、壁灯、路灯、灯带），领地界碑与队伍旗，犬项圈与犬粮，滑翔蝠等。均需维护者逐项确认。
7. **设计稿之间的差异**：区域建造器篇说“三级后出现”又给出一级至三级的区域上限，这里按“能力档位 t1 至 t3，整体在三级产线后解锁”处理，待确认。
