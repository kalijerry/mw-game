# 魔法类详细内容清单

**状态**　提案，待维护者确认。关联 #163。本文件把本目录各篇设计里出现的设备、材料、装备与耗材整理成逐条清单，只列我们自己需要的内容，覆盖面大于单篇。

**与本目录的对应**　最后一列“来源篇”写本目录文件名（不含 `.md`）。词汇见 `README.md`，数值以各篇为准，本表只写一句话作用。

**ID 约定**　全部写作 `base:xxx`，小写下划线，全局唯一。已登记的 `base:workbench`、`base:assembler`、`base:furnace`、`base:generator`、`base:tank`、`base:press`、`base:chest`、`base:warehouse`、`base:cable_t*`、`base:pipe_t*`、`base:fluid_pipe_t*` 等沿用原 id，不在此重复登记。档位后缀沿用 `_t0` 到 `_t9`；本类别只用到 `_t1` 到 `_t5`。

**档位含义**　`t0` 为手工首件，`t1` 起对应 0004 的能级。档位列写“t1-t3”表示按 id 规则展开，规则在节首说明。“—”表示不属于某一能级（谐质、数据标识）。


## 1. 谐质与基础资源

谐质以流体式资源存放和运输，id 用 `base:essence_*`；样本是登记凭证而非可堆叠材料。

| id | 名称 | 档位 | 一句话作用 | 来源篇 |
| --- | --- | --- | --- | --- |
| `base:essence_rigid` | 刚（基谐） | — | 基谐之一，表示结构；谐场塔、析谐炉、谐罐的基本流转单位 | `essence-research` |
| `base:essence_flow` | 流（基谐） | — | 基谐之一，表示运动；谐场塔、析谐炉、谐罐的基本流转单位 | `essence-research` |
| `base:essence_blaze` | 炽（基谐） | — | 基谐之一，表示热与能；谐场塔、析谐炉、谐罐的基本流转单位 | `essence-research` |
| `base:essence_decay` | 蚀（基谐） | — | 基谐之一，表示衰变；谐场塔、析谐炉、谐罐的基本流转单位 | `essence-research` |
| `base:essence_tough` | 韧（合谐） | — | 由刚流各 1 谐合成 2 谐；不可拆回基谐 | `essence-research` |
| `base:essence_cast` | 铸（合谐） | — | 由刚炽各 1 谐合成 2 谐；不可拆回基谐 | `essence-research` |
| `base:essence_rust` | 锈（合谐） | — | 由刚蚀各 1 谐合成 2 谐；不可拆回基谐 | `essence-research` |
| `base:essence_steam` | 汽（合谐） | — | 由流炽各 1 谐合成 2 谐；不可拆回基谐 | `essence-research` |
| `base:essence_silt` | 淤（合谐） | — | 由流蚀各 1 谐合成 2 谐；不可拆回基谐 | `essence-research` |
| `base:essence_cinder` | 烬（合谐） | — | 由炽蚀各 1 谐合成 2 谐；不可拆回基谐 | `essence-research` |
| `base:essence_free` | 游离谐 | — | 高阶注谐的副产物，可储存、运输、做终局材料或燃料；不作用于玩家 | `corruption-tier-gear` |
| `base:life_essence` | 生质 | — | 由有机废料转化的液体，灌注祭坛与区域装置的消耗资源 | `life-essence-altar` |
| `base:research_sample` | 研究样本 | — | 首次析谐某物品登记的样本凭证，团队共享，按谐谱合计解锁研究 | `essence-research` |
| `base:sample_supplement` | 补录样本 | — | 资料机补录出的第二、第三份样本（每种物品至多补录 2 次） | `knowledge-conversion` |

## 2. 祭坛与仪式方块

注谐台沿用 0004 的档位；仪式条目为数据标识，不对应物品。

| id | 名称 | 档位 | 一句话作用 | 来源篇 |
| --- | --- | --- | --- | --- |
| `base:infusion_pedestal_center` | 注谐中心底座 | t0-t3 | 放主材，下方有供料口 | `essence-research` |
| `base:infusion_pedestal_side` | 注谐副底座 | t0-t3 | 每台注谐台周围最多 8 个，按对称成对提高稳定度 | `essence-research` |
| `base:life_altar_core_t1` | 生质祭坛核心 1 级 | t1 | 无符文位，基础储量 10,000 毫升、灌注每秒 20 毫升 | `life-essence-altar` |
| `base:life_altar_core_t2` | 生质祭坛核心 2 级 | t2 | 8 个符文位，可按符文扩容提速 | `life-essence-altar` |
| `base:life_altar_core_t3` | 生质祭坛核心 3 级 | t3 | 更多符文位，供三级灌注配方（符文位数待定） | `life-essence-altar` |
| `base:life_altar_rune_capacity` | 容量符文 | t2 | 祭坛储量 +2,000 毫升 | `life-essence-altar` |
| `base:life_altar_rune_speed` | 速度符文 | t2 | 灌注速度每秒 +5 毫升 | `life-essence-altar` |
| `base:life_altar_base` | 祭坛底座方块 | t1-t3 | 搭建祭坛结构的外壳方块，沿用能级配色 | `life-essence-altar` |
| `base:ritual_altar` | 环境祭台 | t1 | 统计半径 8 格环境方块得出环境分，决定储量与恢复 | `ritual-circles` |
| `base:ritual_circle_r3` | 法阵（半径 3） | t1 | 支持 一 阶仪式的范围法阵 | `ritual-circles` |
| `base:ritual_circle_r5` | 法阵（半径 5） | t2 | 支持 二 阶仪式的范围法阵 | `ritual-circles` |
| `base:ritual_circle_r7` | 法阵（半径 7） | t3 | 支持 三 阶仪式的范围法阵 | `ritual-circles` |
| `base:ritual_circle_mark` | 法阵刻线 | t1-t3 | 组成法阵图案的地面方块，数量随半径增加 | `ritual-circles` |
| `base:brew_cauldron` | 熬釜 | t1 | 容量 6 点，一基料加若干修饰，无失败 | `ritual-circles` |
| `base:ritual_growth` | 仪式：催长 | t1-t3 | 加速范围内作物生长（一阶）；仪式配方数据而非物品，列此处便于对照 | `ritual-circles` |
| `base:ritual_refill` | 仪式：补谐 | t1-t3 | 为范围内设备一次性补满谐罐（二阶）；仪式配方数据而非物品，列此处便于对照 | `ritual-circles` |
| `base:ritual_harvest_boost` | 仪式：丰收 | t1-t3 | 范围内作物下次收获增产（三阶）；仪式配方数据而非物品，列此处便于对照 | `ritual-circles` |

## 3. 设施与机器

沿用已有 `base:workbench`、`base:assembler`、`base:furnace`、`base:generator`、`base:tank`、`base:press` 作通用设备，本节只列魔法线新增设备。谐罐为独立 id，不与 `base:tank` 混用。

| id | 名称 | 档位 | 一句话作用 | 来源篇 |
| --- | --- | --- | --- | --- |
| `base:essence_pot` | 谐锅 | t0 | 无需供电，热源上析出谐谱一半，4 种各 20 谐 | `essence-research` |
| `base:essence_furnace` | 析谐炉 | t1 | 每件 4 秒、每秒 10 能，析出完整谐谱；9 格投料格 | `furnace-feed-grate` |
| `base:essence_tower` | 谐场塔 | t1 | 按每秒固定量从所在区谐场取用并输出“流” | `essence-research` |
| `base:research_desk` | 研究台 | t1 | 列出研究所需样本谐质，确认解锁 | `essence-research` |
| `base:infusion_table_t1` | 注谐台 1 级 | t1 | 手摆谐罐供料，每秒 5 谐（首件） | `infusion-interface` |
| `base:infusion_table_t2` | 注谐台 2 级 | t2 | 接供料口与管道，每秒 10 谐 | `infusion-interface` |
| `base:infusion_table_t3` | 注谐台 3 级 | t3 | 接存储网络并与机械臂全自动运行 | `infusion-interface` |
| `base:essence_tank` | 谐罐 | t1 | 容量 64 谐，一罐一种谐质 | `infusion-interface` |
| `base:essence_tank_reinforced` | 加固谐罐 | t2 | 容量 256 谐，进出速率同普通罐 | `infusion-interface` |
| `base:essence_tank_dense` | 高密度谐罐 | t3 | 容量 1,024 谐，出料每秒最多 2 谐，仅作储备 | `automation-arms` |
| `base:essence_charger` | 充谐台 | t1 | 给谐导棒从谐罐补谐每秒 10，或用电补“流” | `wand-industrial-assembly` |
| `base:essence_generator` | 谐能发电机 | t1 | 只烧“炽”，每谐 4 能量、每秒至多 2 谐 | `essence-power-bridge` |
| `base:data_press` | 资料机 | t1 | 8 件已登记同种物品换 1 份补录样本 | `knowledge-conversion` |
| `base:replicator` | 样本复制舱 | t2 | 复制可复制的有机材料，耗 2 倍谐谱，每件 6 秒、每秒 20 能 | `sample-replication` |
| `base:overcharge_table` | 超限台 | t2 | 把工具模块提到普通上限之上，至多 2 级 | `enchantment-overcharge` |
| `base:merge_table` | 合并台 | t2 | 两件同部位装备合并一次，耗韧 20、汽 20 | `equipment-merge` |
| `base:augment_pod` | 改装舱 | t2 | 多格结构，5 个改装槽 | `body-augment-slots` |
| `base:life_reactor` | 生质反应釜 | t1 | 把有机废料转为生质，每份 20 毫升 | `life-essence-altar` |
| `base:constant_water_tank` | 恒流水罐 | t1 | 不耗能，每秒出水 100 毫升，每区至多 4 个生效 | `knowledge-conversion` |
| `base:freq_chest` | 频码共享箱 | t1 | 同区同频码至多 4 箱共享 27 格库存 | `knowledge-conversion` |
| `base:relay_port` | 中继口 | t2 | 绑定 16 格内同区设备某一面，每台至多被 2 个绑定 | `remote-interaction-devices` |
| `base:machine_mover` | 整体搬迁器 | t2 | 拿起设备并保留全部状态，放下后续跑 | `remote-interaction-devices` |
| `base:timed_arm` | 定时操作臂 | t2 | 按固定间隔执行设备声明的“使用”动作 | `remote-interaction-devices` |
| `base:ash_burner` | 灰渣炉 | t1 | 燃烧石粉或尾砂，每秒 8 能量 | `flower-mana-network` |
| `base:thermal_pile` | 温差桩 | t2 | 两侧接热冷流体，每 100 度温差每秒 1 能量 | `flower-mana-network` |
| `base:decay_stack` | 衰谐堆 | t2 | 燃烧游离谐，每谐 10 能量，每秒至多 1 谐 | `flower-mana-network` |
| `base:beam_relay` | 光束中继 | t1 | 直线传能，每段最长 12 格，损耗 1/20 带余数 | `flower-mana-network` |
| `base:area_harvester` | 区域收割装置 | t2 | 从储能池或生质账户取用，范围内自动收割 | `life-essence-altar` |
| `base:area_planter` | 区域种植装置 | t2 | 范围内自动种植，同属区域功能装置 | `flower-mana-network` |
| `base:area_collector` | 区域吸附装置 | t2 | 范围内把掉落物吸入指定容器 | `life-essence-altar` |
| `base:spinner` | 纺纱机 | t1 | 4 份纤维得 1 卷纱，2 秒 | `fiber-weaving-equipment` |
| `base:loom` | 织布机 | t1 | 6 卷纱得 1 匹布，6 秒 | `fiber-weaving-equipment` |
| `base:sewing_table` | 缝纫台 | t1 | 8 匹布得 1 件工装外套 | `fiber-weaving-equipment` |
| `base:enrich_table` | 谐质富集台 | t2 | 1 块矿石加刚 4 得 1 簇矿晶 | `fiber-weaving-equipment` |
| `base:lathe_wand` | 棒身车床 | t1 | 把杆车成谐导棒棒身（也可复用通用车床） | `wand-industrial-assembly` |
| `base:stability_press` | 稳谐砖压机 | t2 | 把游离谐等压制成稳谐砖 | `warp-events` |
| `base:node_core` | 谐场核 | t3 | 放置后所在区谐场上限 +500、恢复 +3，每区至多 2 个 | `node-crafting` |

## 4. 谐质与谐场的网络、线缆与存储

`base:cable_t*`、`base:pipe_t*`、`base:fluid_pipe_t*` 沿用；此处只补谐质专用部件。元件容量只给出第 1 级，2、3 级数字待存储网络类别定稿。

| id | 名称 | 档位 | 一句话作用 | 来源篇 |
| --- | --- | --- | --- | --- |
| `base:essence_pipe` | 谐质管道 | t1-t3 | 复用 `base:fluid_pipe_t*` 的逐段限速规则，需单独染色标识谐质 | `essence-network-storage` |
| `base:essence_cell_t1` | 谐质存储元件 1 级 | t1 | 4 种、共 1,000 谐 | `essence-network-storage` |
| `base:essence_cell_t2` | 谐质存储元件 2 级 | t2 | 8 种、共 8,000 谐（待定） | `essence-network-storage` |
| `base:essence_cell_t3` | 谐质存储元件 3 级 | t3 | 16 种、共 64,000 谐（待定） | `essence-network-storage` |
| `base:essence_converter` | 谐质转换口 | t1 | 网络与谐罐之间吸入或放出谐质 | `essence-network-storage` |
| `base:essence_supply_port` | 谐质供给口 | t1 | 按设备批次清单领取已预留谐质，每秒上限 20 谐 | `essence-network-storage` |
| `base:essence_terminal` | 谐质终端 | t1 | 显示谐质存量、预览缺口并下单 | `essence-network-storage` |
| `base:essence_field_meter` | 谐场读数牌 | t1 | 显示所在区谐场当前值、上限与每秒恢复 | `essence-research` |
| `base:essence_comparator` | 谐量比较器 | t1 | 输出 ⌊15×量÷容量⌋ 的强度信号 | `signal-essence-automation` |
| `base:essence_hysteresis` | 滞回开关 | t1 | 按上下限向上游发出或撤销需求 | `signal-essence-automation` |
| `base:essence_demand_link` | 需求回传线 | t2 | 把需求信号送至析谐炉跳过模式 | `signal-essence-automation` |

## 5. 自动化设备

机械臂按能级成组；其余为无供电的小件。

| id | 名称 | 档位 | 一句话作用 | 来源篇 |
| --- | --- | --- | --- | --- |
| `base:infusion_arm_t1` | 注谐机械臂 1 级 | t1 | 取主副材摆放底座，每放一件 500 毫秒、每秒 5 能 | `automation-arms` |
| `base:infusion_arm_t2` | 注谐机械臂 2 级 | t2 | 同上，支持 8 副底座与布局预设 | `automation-arms` |
| `base:infusion_arm_t3` | 注谐机械臂 3 级 | t3 | 同上，接存储网络供料 | `automation-arms` |
| `base:infusion_layout_card` | 布局预设卡 | t1-t3 | 记录配方自带的底座布局，保证稳定度 | `automation-arms` |
| `base:feed_grate_filter` | 投料格过滤器 | t1 | 给析谐炉投料格设白名单 | `furnace-feed-grate` |
| `base:feed_mode_switch` | 投料模式开关 | t1 | 顺序或跳过模式切换 | `furnace-feed-grate` |
| `base:relay_binder` | 中继绑定器 | t2 | 手持工具，选定设备面与中继口配对 | `remote-interaction-devices` |
| `base:arm_action_card` | 操作臂动作卡 | t2 | 写入设备声明的可执行动作与间隔 | `remote-interaction-devices` |

## 6. 研究与知识物品

研究项为数据标识，不是物品；共享研究进度按团队计。

| id | 名称 | 档位 | 一句话作用 | 来源篇 |
| --- | --- | --- | --- | --- |
| `base:harmony_scanner` | 谐谱读取仪 | t1 | 手持，显示物品或方块的谐谱与来源配方 | `essence-research` |
| `base:research_log` | 研究笔记 | t1 | 记录已登记样本与待解锁研究，团队共享 | `essence-research` |
| `base:research_essence_basic` | 研究项：谐质基础 | — | 解锁谐锅、析谐炉、谐罐（数据标识） | `essence-research` |
| `base:research_infusion_basic` | 研究项：注谐入门 | — | 解锁注谐台与稳定度规则（数据标识） | `essence-research` |
| `base:research_field_basic` | 研究项：谐场勘测 | — | 解锁谐场塔与读数牌（数据标识） | `essence-research` |
| `base:research_network_link` | 研究项：谐质联网 | — | 解锁谐质元件、供给口（数据标识） | `essence-research` |
| `base:research_automation_arm` | 研究项：注谐自动化 | — | 解锁机械臂（数据标识） | `essence-research` |
| `base:research_node_craft` | 研究项：谐场核制造 | — | 解锁谐场核（数据标识） | `essence-research` |
| `base:research_life_altar` | 研究项：生质灌注 | — | 解锁祭坛与反应釜（数据标识） | `essence-research` |
| `base:research_ritual_basic` | 研究项：环境仪式 | — | 解锁环境祭台、法阵、熬釜（数据标识） | `essence-research` |
| `base:research_overcharge` | 研究项：超限强化 | — | 解锁超限台（数据标识） | `essence-research` |
| `base:research_merge_equip` | 研究项：装备合并 | — | 解锁合并台（数据标识） | `essence-research` |
| `base:research_augment` | 研究项：机体改装 | — | 解锁改装舱（数据标识） | `essence-research` |
| `base:research_replicate` | 研究项：样本复制 | — | 解锁复制舱（数据标识） | `essence-research` |
| `base:research_wand_craft` | 研究项：谐导棒 | — | 解锁棒身与端帽（数据标识） | `essence-research` |
| `base:research_corrupt_alloy` | 研究项：蚀钢冶炼 | — | 解锁蚀钢与蚀钢工具（数据标识） | `essence-research` |
| `base:research_remote_ops` | 研究项：远程操作 | — | 解锁中继口等（数据标识） | `essence-research` |

## 7. 装备

每档一行。谐织盔甲、谐导棒、工装外套按能级一至五级成组；灌质钢工具二、三级，蚀钢工具四、五级。

| id | 名称 | 档位 | 一句话作用 | 来源篇 |
| --- | --- | --- | --- | --- |
| `base:harmony_helmet_t1` | 谐织头盔 一级 | t1 | 谐织盔甲：防护、2 个模块位，不附带负面状态 | `life-essence-gear` |
| `base:harmony_chest_t1` | 谐织胸甲 一级 | t1 | 谐织盔甲：防护、2 个模块位，不附带负面状态 | `life-essence-gear` |
| `base:harmony_legs_t1` | 谐织护腿 一级 | t1 | 谐织盔甲：防护、2 个模块位，不附带负面状态 | `life-essence-gear` |
| `base:harmony_boots_t1` | 谐织靴子 一级 | t1 | 谐织盔甲：防护、2 个模块位，不附带负面状态 | `life-essence-gear` |
| `base:harmony_helmet_t2` | 谐织头盔 二级 | t2 | 谐织盔甲：防护、2 个模块位，不附带负面状态 | `life-essence-gear` |
| `base:harmony_chest_t2` | 谐织胸甲 二级 | t2 | 谐织盔甲：防护、2 个模块位，不附带负面状态 | `life-essence-gear` |
| `base:harmony_legs_t2` | 谐织护腿 二级 | t2 | 谐织盔甲：防护、2 个模块位，不附带负面状态 | `life-essence-gear` |
| `base:harmony_boots_t2` | 谐织靴子 二级 | t2 | 谐织盔甲：防护、2 个模块位，不附带负面状态 | `life-essence-gear` |
| `base:harmony_helmet_t3` | 谐织头盔 三级 | t3 | 谐织盔甲：防护、2 个模块位，不附带负面状态 | `life-essence-gear` |
| `base:harmony_chest_t3` | 谐织胸甲 三级 | t3 | 谐织盔甲：防护、2 个模块位，不附带负面状态 | `life-essence-gear` |
| `base:harmony_legs_t3` | 谐织护腿 三级 | t3 | 谐织盔甲：防护、2 个模块位，不附带负面状态 | `life-essence-gear` |
| `base:harmony_boots_t3` | 谐织靴子 三级 | t3 | 谐织盔甲：防护、2 个模块位，不附带负面状态 | `life-essence-gear` |
| `base:harmony_helmet_t4` | 谐织头盔 四级 | t4 | 谐织盔甲：防护、2 个模块位，不附带负面状态 | `life-essence-gear` |
| `base:harmony_chest_t4` | 谐织胸甲 四级 | t4 | 谐织盔甲：防护、2 个模块位，不附带负面状态 | `life-essence-gear` |
| `base:harmony_legs_t4` | 谐织护腿 四级 | t4 | 谐织盔甲：防护、2 个模块位，不附带负面状态 | `life-essence-gear` |
| `base:harmony_boots_t4` | 谐织靴子 四级 | t4 | 谐织盔甲：防护、2 个模块位，不附带负面状态 | `life-essence-gear` |
| `base:harmony_helmet_t5` | 谐织头盔 五级 | t5 | 谐织盔甲：防护、2 个模块位，不附带负面状态 | `life-essence-gear` |
| `base:harmony_chest_t5` | 谐织胸甲 五级 | t5 | 谐织盔甲：防护、2 个模块位，不附带负面状态 | `life-essence-gear` |
| `base:harmony_legs_t5` | 谐织护腿 五级 | t5 | 谐织盔甲：防护、2 个模块位，不附带负面状态 | `life-essence-gear` |
| `base:harmony_boots_t5` | 谐织靴子 五级 | t5 | 谐织盔甲：防护、2 个模块位，不附带负面状态 | `life-essence-gear` |
| `base:wand_t1` | 谐导棒 一级 | t1 | 四基谐各 50 容量 | `wand-industrial-assembly` |
| `base:wand_cap_t1` | 谐导棒端帽 一级 | t1 | 由组装机用板与同级控制板组装，决定容量 | `wand-industrial-assembly` |
| `base:wand_t2` | 谐导棒 二级 | t2 | 四基谐各 150 容量 | `wand-industrial-assembly` |
| `base:wand_cap_t2` | 谐导棒端帽 二级 | t2 | 由组装机用板与同级控制板组装，决定容量 | `wand-industrial-assembly` |
| `base:wand_t3` | 谐导棒 三级 | t3 | 四基谐各 400 容量 | `wand-industrial-assembly` |
| `base:wand_cap_t3` | 谐导棒端帽 三级 | t3 | 由组装机用板与同级控制板组装，决定容量 | `wand-industrial-assembly` |
| `base:wand_shaft_iron` | 谐导棒棒身（铁） | t0-t3 | 车床从杆加工，只影响外观与耐久 | `wand-industrial-assembly` |
| `base:wand_shaft_copper` | 谐导棒棒身（铜） | t0-t3 | 车床从杆加工，只影响外观与耐久 | `wand-industrial-assembly` |
| `base:wand_shaft_bronze` | 谐导棒棒身（青铜） | t0-t3 | 车床从杆加工，只影响外观与耐久 | `wand-industrial-assembly` |
| `base:wand_shaft_steel` | 谐导棒棒身（钢） | t0-t3 | 车床从杆加工，只影响外观与耐久 | `wand-industrial-assembly` |
| `base:wand_shaft_gold` | 谐导棒棒身（金） | t0-t3 | 车床从杆加工，只影响外观与耐久 | `wand-industrial-assembly` |
| `base:work_jacket_t1` | 工装外套 一级 | t1 | 缝纫台制作，2 个模块位，可装改装模块 | `fiber-weaving-equipment` |
| `base:work_jacket_t2` | 工装外套 二级 | t2 | 缝纫台制作，2 个模块位，可装改装模块 | `fiber-weaving-equipment` |
| `base:work_jacket_t3` | 工装外套 三级 | t3 | 缝纫台制作，2 个模块位，可装改装模块 | `fiber-weaving-equipment` |
| `base:infused_pickaxe_t2` | 灌质钢镐 二级 | t2 | 耐久 1,000，账户余量够则每次使用后扣 5 毫升修复 1 点 | `life-essence-gear` |
| `base:infused_axe_t2` | 灌质钢斧 二级 | t2 | 耐久 1,000，账户余量够则每次使用后扣 5 毫升修复 1 点 | `life-essence-gear` |
| `base:infused_shovel_t2` | 灌质钢铲 二级 | t2 | 耐久 1,000，账户余量够则每次使用后扣 5 毫升修复 1 点 | `life-essence-gear` |
| `base:infused_hoe_t2` | 灌质钢锄 二级 | t2 | 耐久 1,000，账户余量够则每次使用后扣 5 毫升修复 1 点 | `life-essence-gear` |
| `base:infused_pickaxe_t3` | 灌质钢镐 三级 | t3 | 耐久 1,000，账户余量够则每次使用后扣 5 毫升修复 1 点 | `life-essence-gear` |
| `base:infused_axe_t3` | 灌质钢斧 三级 | t3 | 耐久 1,000，账户余量够则每次使用后扣 5 毫升修复 1 点 | `life-essence-gear` |
| `base:infused_shovel_t3` | 灌质钢铲 三级 | t3 | 耐久 1,000，账户余量够则每次使用后扣 5 毫升修复 1 点 | `life-essence-gear` |
| `base:infused_hoe_t3` | 灌质钢锄 三级 | t3 | 耐久 1,000，账户余量够则每次使用后扣 5 毫升修复 1 点 | `life-essence-gear` |
| `base:decay_steel_pickaxe_t4` | 蚀钢镐 四级 | t4 | 相邻同类方块连锁采掘最多 9 格，每格多耗 1 耐久 | `corruption-tier-gear` |
| `base:decay_steel_axe_t4` | 蚀钢斧 四级 | t4 | 相邻同类方块连锁采掘最多 9 格，每格多耗 1 耐久 | `corruption-tier-gear` |
| `base:decay_steel_shovel_t4` | 蚀钢铲 四级 | t4 | 相邻同类方块连锁采掘最多 9 格，每格多耗 1 耐久 | `corruption-tier-gear` |
| `base:decay_steel_pickaxe_t5` | 蚀钢镐 五级 | t5 | 相邻同类方块连锁采掘最多 9 格，每格多耗 1 耐久 | `corruption-tier-gear` |
| `base:decay_steel_axe_t5` | 蚀钢斧 五级 | t5 | 相邻同类方块连锁采掘最多 9 格，每格多耗 1 耐久 | `corruption-tier-gear` |
| `base:decay_steel_shovel_t5` | 蚀钢铲 五级 | t5 | 相邻同类方块连锁采掘最多 9 格，每格多耗 1 耐久 | `corruption-tier-gear` |
| `base:augment_night_vision` | 改装项目：夜视 | — | 占 1 槽；便利项，卸下返还一半成本 | `body-augment-slots` |
| `base:augment_high_jump` | 改装项目：高跳 | — | 占 1 槽；便利项，卸下返还一半成本 | `body-augment-slots` |
| `base:augment_heat_resist` | 改装项目：耐热 | — | 占 1 槽；便利项，卸下返还一半成本 | `body-augment-slots` |
| `base:augment_load_ext` | 改装项目：负重扩展 | — | 占 2 槽；便利项，卸下返还一半成本 | `body-augment-slots` |
| `base:merged_gear_mark` | 合并标记 | — | 标记已合并装备，不可再合并（数据标记） | `equipment-merge` |
| `base:life_orb_t1` | 储质宝珠 1 级 | t1 | 账户上限 5,000 毫升 | `life-essence-altar` |
| `base:life_orb_t2` | 储质宝珠 2 级 | t2 | 账户上限 25,000 毫升 | `life-essence-altar` |

## 8. 附魔与升级

采用模块代替随机附魔；超限与合并是数据规则。

| id | 名称 | 档位 | 一句话作用 | 来源篇 |
| --- | --- | --- | --- | --- |
| `base:module_speed` | 工具模块：采掘速度 | t1-t3 | 普通上限 3 级，另可超限至多 2 级 | `enchantment-overcharge` |
| `base:module_range` | 工具模块：范围 | t1-t3 | 普通上限 3 级，另可超限至多 2 级 | `enchantment-overcharge` |
| `base:module_save` | 工具模块：耐久节省 | t1-t3 | 普通上限 3 级，另可超限至多 2 级 | `enchantment-overcharge` |
| `base:overcharge_1` | 超限一级成本 | — | 刚 16、炽 16，每工具超限合计不超过 3 | `enchantment-overcharge` |
| `base:overcharge_2` | 超限二级成本 | — | 刚 32、炽 32；拆下返还一半 | `enchantment-overcharge` |
| `base:module_slot_tool` | 工具模块位 | — | 工具上放模块的位置（数据） | `enchantment-overcharge` |
| `base:module_blank` | 空白模块 | t1-t3 | 压机冲压的模块基座，装入后成各类模块 | `enchantment-overcharge` |

## 9. 消耗品

药剂只做效率类增益，无负面状态。

| id | 名称 | 档位 | 一句话作用 | 来源篇 |
| --- | --- | --- | --- | --- |
| `base:stabilizer_brick` | 稳谐砖 | t2 | 投入失稳注谐台，计数清零并恢复开工 | `warp-events` |
| `base:brew_base_swift` | 熬釜基料：速作 | t1 | 占 2 点，决定药剂效果种类 | `ritual-circles` |
| `base:brew_base_light` | 熬釜基料：轻足 | t1 | 占 2 点，决定药剂效果种类 | `ritual-circles` |
| `base:brew_base_hardy` | 熬釜基料：坚韧 | t1 | 占 2 点，决定药剂效果种类 | `ritual-circles` |
| `base:brew_base_keen` | 熬釜基料：明视 | t1 | 占 2 点，决定药剂效果种类 | `ritual-circles` |
| `base:brew_mod_extend` | 熬釜修饰：延时 | t1 | 占 1 点，时长 ×2 | `ritual-circles` |
| `base:brew_mod_amplify` | 熬釜修饰：增强 | t1 | 占 2 点，强度 +1 | `ritual-circles` |
| `base:brew_mod_spread` | 熬釜修饰：扩散 | t1 | 占 2 点，变范围效果 | `ritual-circles` |
| `base:potion_swift` | 速作药剂 | t1 | 熬釜产出的工作效率类药剂 | `ritual-circles` |
| `base:potion_light` | 轻足药剂 | t1 | 熬釜产出的工作效率类药剂 | `ritual-circles` |
| `base:potion_hardy` | 坚韧药剂 | t1 | 熬釜产出的工作效率类药剂 | `ritual-circles` |
| `base:potion_keen` | 明视药剂 | t1 | 熬釜产出的工作效率类药剂 | `ritual-circles` |
| `base:organic_waste` | 有机废料 | — | 腐烂食物、作物残渣等，反应釜原料 | `life-essence-altar` |
| `base:cleansing_cloth` | 抹净布 | t1 | 清除谐场核等装置的残留绑定标记（待定） | `node-crafting` |
| `base:repair_paste_infused` | 灌质修复剂 | t2 | 工作台修理“待修”工具 | `life-essence-gear` |

## 10. 材料

矿晶沿用矿种分组，`base:ore_cluster_<矿种>`；基础金属沿用材料形态模板（`base:<材料>_<形态>`）。

| id | 名称 | 档位 | 一句话作用 | 来源篇 |
| --- | --- | --- | --- | --- |
| `base:stable_core` | 稳频元件 | t2 | 谐场核的主材，也有注谐路线 | `node-crafting` |
| `base:decay_steel_ingot` | 蚀钢锭 | t3 | 注谐产物，稳定度 80，副产游离谐 2 | `corruption-tier-gear` |
| `base:infused_steel_ingot` | 灌质钢锭 | t2 | 1 块钢锭灌注 500 毫升生质 | `life-essence-gear` |
| `base:fiber` | 纤维 | t0 | 纺纱原料 | `fiber-weaving-equipment` |
| `base:yarn` | 纱 | t1 | 4 份纤维纺成 1 卷 | `fiber-weaving-equipment` |
| `base:cloth` | 布 | t1 | 6 卷纱织成 1 匹 | `fiber-weaving-equipment` |
| `base:ore_cluster_iron` | 铁矿晶 | t2 | 1 块矿石加刚 4，粉碎得 3 份矿粉 | `fiber-weaving-equipment` |
| `base:ore_cluster_copper` | 铜矿晶 | t2 | 同上 | `fiber-weaving-equipment` |
| `base:ore_cluster_tin` | 锡矿晶 | t2 | 同上 | `fiber-weaving-equipment` |
| `base:ore_cluster_lead` | 铅矿晶 | t2 | 同上 | `fiber-weaving-equipment` |
| `base:ore_cluster_gold` | 金矿晶 | t2 | 同上 | `fiber-weaving-equipment` |
| `base:ore_cluster_zinc` | 锌矿晶 | t2 | 同上 | `fiber-weaving-equipment` |
| `base:ore_cluster_nickel` | 镍矿晶 | t2 | 同上 | `fiber-weaving-equipment` |
| `base:ore_cluster_silver` | 银矿晶 | t2 | 同上 | `fiber-weaving-equipment` |
| `base:harmony_dust` | 谐粉 | t1 | 谐锅与析谐副产的细粉，供熬釜与注谐辅料 | `essence-research` |
| `base:node_cap` | 谐场核基座 | t3 | 放置谐场核的专用底座 | `node-crafting` |
| `base:rune_blank` | 空白符文 | t2 | 雕刻容量或速度符文的坯料 | `life-essence-altar` |

## 11. 装饰方块

可选内容，后续与建筑类别统一。

| id | 名称 | 档位 | 一句话作用 | 来源篇 |
| --- | --- | --- | --- | --- |
| `base:deco_stone_brick` | 谐纹石砖 | t0 | 纯装饰，无功能，同质材可染色 | `ritual-circles` |
| `base:deco_glass` | 谐纹玻璃 | t0 | 纯装饰，无功能，同质材可染色 | `ritual-circles` |
| `base:deco_lamp` | 谐灯 | t0 | 纯装饰，无功能，同质材可染色 | `ritual-circles` |
| `base:deco_pillar` | 祭坛立柱 | t0 | 纯装饰，无功能，同质材可染色 | `ritual-circles` |
| `base:deco_floor` | 仪式地砖 | t0 | 纯装饰，无功能，同质材可染色 | `ritual-circles` |
| `base:deco_banner` | 谐纹旗 | t0 | 纯装饰，无功能，同质材可染色 | `ritual-circles` |
| `base:infusion_frame_t1` | 注谐台框架 一级 | t1 | 注谐台外观件，不改变功能 | `infusion-interface` |
| `base:infusion_frame_t2` | 注谐台框架 二级 | t2 | 注谐台外观件，不改变功能 | `infusion-interface` |
| `base:infusion_frame_t3` | 注谐台框架 三级 | t3 | 注谐台外观件，不改变功能 | `infusion-interface` |

## 数量汇总

| 节 | 条目数 |
| --- | ---: |
| 谐质与基础资源 | 14 |
| 祭坛与仪式方块 | 17 |
| 设施与机器 | 37 |
| 谐质与谐场的网络、线缆与存储 | 11 |
| 自动化设备 | 8 |
| 研究与知识物品 | 17 |
| 装备 | 55 |
| 附魔与升级 | 7 |
| 消耗品 | 15 |
| 材料 | 17 |
| 装饰方块 | 9 |
| 合计 | 207 |

## 待补与其他类的交界

- **控制板、杆、板、线缆等通用件**：属于电力与装配类别，本类只引用，不重复登记。
- **储能池、农业、食品废料**：生质与区域装置依赖储能池和农业产线，交界在对应类别。
- **存储网络本体**：谐质元件第 2、3 级容量、网络通道预算待存储类别定稿。
- **战斗与防护数值**：谐织盔甲、蚀钢工具的具体防护值待装备类统一规划。
- **仪式配方**：法阵的一、二、三阶仪式只列了三种，后续补充。
- **装饰方块**：待建筑类统一风格后补贴图方案。
- **标记“待定”的条目**：抹净布、元件 2、3 级容量、祭坛 3 级符文位数，需维护者确认。
