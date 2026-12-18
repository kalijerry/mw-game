# 物流类详细内容清单

**状态**　提案，待维护者确认。关联任务 #160。本文把 `docs/design/logistics/` 各篇出现过的设备、材料、组件、工具和外观件逐项列成清单，并补上设计里隐含但没写明的必需内容，如每档变体、各形态耗材、升级件、封存形态。机制与数值以各篇为准，本文不改规则。

## 与本目录各篇的对应

| 范围 | 对应篇 |
| --- | --- |
| 本文完整列出 | `tiered-chests.md`、`tiered-tanks.md`、`drawers.md`、`bulk-barrels.md`、`mass-storage.md`、`early-pipes.md`、`adjacent-transfer.md`、`machine-covers.md`、`pipes-by-material.md`、`transfer-nodes.md`、`bundled-conduits.md`、`routed-pipes.md`、`inventory-programs.md`、`frequency-storage.md`、`remote-interface.md` |
| 只留指针，见第 11 节 | `storage-network.md`、`autocrafting.md`、`fluid-network.md`、`recipe-to-pattern.md`、`remote-terminal.md`、`tunnel-manager.md`（由存储网络内容线程负责） |

## ID 约定

1. 全部写作 `base:小写下划线名`，全局唯一。已登记的标识原样沿用：`base:chest`、`base:tank`、`base:warehouse`、`base:pipe`、`base:pipe_t0` 至 `base:pipe_t7`、`base:fluid_pipe`、`base:fluid_pipe_t0` 至 `base:fluid_pipe_t7`，表中以「已登记」标出。`base:pipe`、`base:fluid_pipe` 是 `_t0` 的旧别名，不另计条目。
2. 档位后缀 `_t0` 至 `_t9` 在**同一族内**按升级顺序从 0 编号，表中的「档位」列同时写出对应的中文级别。管道、线槽能量条、单品库、单液库的 `_tN` 对应材料加工档或能级 N（八档，`_t8`、`_t9` 预留）。箱、罐、面件等小族只用到前几档。
3. 表中 `{0..7}` 表示展开成 `_t0` 至 `_t7` 共 8 个 id，`{a,b}` 表示列举展开，每个展开项算一条。
4. 品种锁、过滤、频码、线号、优先级、触发间隔、程序图都是设备的设置，不是物品，不单独列 id。
5. **封存形态不另设 id。** 拆下后封存内容的容器沿用原 id，内容作为该物品的数据携带，因此没有「封存桶」「封存罐」之类的重复条目。
6. 本类没有需要持续补给的耗材。动力由电力或发条提供，发条圈数是设备状态，不是物品。

## 1. 箱与桶与抽屉（就地容器）

| id | 名称 | 档位 | 作用 | 来源篇 |
| --- | --- | --- | --- | --- |
| `base:chest` | 木箱（已登记） | t0 一级 | 24 格，起步容器 | tiered-chests |
| `base:chest_t{1..3}` | 铜箍箱、铁皮箱、钢柜 | t1 至 t3 二至四级 | 36、54、72 格；钢柜允许用搬运钩整箱封存 | tiered-chests |
| `base:warehouse` | 仓库（已登记） | 待定 | 现有标识，用途与档位待维护者确认，见第 12 节 | 无 |
| `base:barrel` | 散货桶 | 单档 | 单品种 4,096 件，品种锁可关 | bulk-barrels |
| `base:barrel_expander` | 扩容环 | 单档 | 每个加 4,096 件，一桶最多 4 个 | bulk-barrels |
| `base:overflow_void_kit` | 溢出销毁件 | 单档 | 满后销毁，须对品种确认一次；桶、抽屉柜、单品库、单液库通用 | bulk-barrels、drawers、mass-storage |
| `base:drawer_{1,2,4}` | 单格柜、双格柜、四格柜 | 按格数 | 每格基础容量 2,048、1,024、512 | drawers |
| `base:drawer_depth_kit` | 加深件 | 单档 | 每个让每格加一倍基础容量，最多 3 个 | drawers |
| `base:drawer_hub` | 联柜器 | 单档 | 连接 12 格内最多 32 个柜子，只进已有品种的格 | drawers |
| `base:drawer_convert` | 换算抽屉 | 单档 | 2 格共用一个总数，只接受双向无损的形态对 | drawers |
| `base:mass_vault_t{0..7}` | 单品库 | t0 至 t7 一至八级 | 单种物品，一级 32,000 件，每级乘 4 | mass-storage |
| `base:mass_tank_t{0..7}` | 单液库 | t0 至 t7 一至八级 | 单种液体，一级 256,000 毫升，每级乘 4 | mass-storage |
| `base:freq_chest` | 同频箱 | 单档 | 18 格，按三位频码共享一份库存 | frequency-storage |

## 2. 储罐

| id | 名称 | 档位 | 作用 | 来源篇 |
| --- | --- | --- | --- | --- |
| `base:tank` | 陶罐（已登记） | t0 一级 | 12,000 毫升，常温 | tiered-tanks |
| `base:tank_t{1..2}` | 铜罐、钢罐 | t1 至 t2 二至三级 | 36,000、96,000 毫升；耐温中温、高温 | tiered-tanks |
| `base:freq_tank` | 同频罐 | 单档 | 16,000 毫升，按频码共享 | frequency-storage |

## 3. 升级件

| id | 名称 | 档位 | 作用 | 来源篇 |
| --- | --- | --- | --- | --- |
| `base:chest_upgrade_t{0..2}` | 箱子升级件 | t0 至 t2 | 就地升一级：木箱到铜箍箱、铜箍箱到铁皮箱、铁皮箱到钢柜 | tiered-chests |
| `base:tank_upgrade_t{0..1}` | 储罐升级件 | t0 至 t1 | 就地升一级：陶罐到铜罐、铜罐到钢罐，液体保留 | tiered-tanks |
| `base:vault_upgrade_t{0..6}` | 单品库升级件 | t0 至 t6 | 整机原位升一级，内容保留 | mass-storage |
| `base:mass_tank_upgrade_t{0..6}` | 单液库升级件 | t0 至 t6 | 整机原位升一级，液体保留 | mass-storage |

## 4. 管道与线槽

### 4.1 物品管与流体管

| id | 名称 | 档位 | 作用 | 来源篇 |
| --- | --- | --- | --- | --- |
| `base:pipe_t{0..7}` | 普通物品管（已登记） | t0 至 t7 | 每段一包最多 4 件，经一段 1,000、500 或 250 毫秒按加工档；拆下时本段货散落 | early-pipes、pipes-by-material |
| `base:pipe_sealed_t{0..7}` | 密封物品管 | t0 至 t7 | 同上吞吐，拆下时货随件封存并保存进度 | early-pipes、routed-pipes |
| `base:pipe_wide_t{0..7}` | 粗物品管 | t0 至 t7 | 用料 3 倍，每段一包最多 8 件；拆下时散落 | pipes-by-material |
| `base:pipe_wide_sealed_t{0..7}` | 密封粗物品管 | t0 至 t7 | 粗管的封存版 | pipes-by-material |
| `base:fluid_pipe_t{0..7}` | 流体管（已登记） | t0 至 t7 | 每秒通过 1,000 × (加工档 + 1) 毫升，按材料定耐温 | pipes-by-material |
| `base:fluid_pipe_wide_t{0..7}` | 粗流体管 | t0 至 t7 | 用料 3 倍，通过量 4 倍 | pipes-by-material |
| `base:fluid_pipe_quad_t{0..7}` | 四路流体管 | t0 至 t7 | 一格 4 条互相隔离的通道，每条为标准管的一半 | pipes-by-material |
| `base:pipe_plug` | 封堵件 | 单档 | 装在管道某一面，断开该面连接 | early-pipes |
| `base:pipe_filter` | 筛管 | 单档 | 白名单最多 9 项，只放行名单内物品 | transfer-nodes |
| `base:pipe_limiter` | 限量管 | 单档 | 其后容器每种物品最多保有设定数量 | transfer-nodes |
| `base:pipe_fork` | 分叉管 | 单档 | 按出口面编号轮流分配，跳过已满出口 | early-pipes |
| `base:pipe_sorter` | 分拣管 | 单档 | 每个出口面一份白名单，最多 6 项 | early-pipes |
| `base:pipe_extractor` | 抽取管 | 单档 | 接在容器上，每次动力脉冲抽一包最多 4 件 | early-pipes |

### 4.2 复合线槽

| id | 名称 | 档位 | 作用 | 来源篇 |
| --- | --- | --- | --- | --- |
| `base:conduit` | 复合线槽壳 | 单档 | 一格最多容纳 4 条（物品、流体、能量、信号各一条），默认各面为送入、线号 1 | bundled-conduits |
| `base:conduit_item` | 物品条 | 单档 | 每段 250 毫秒、一包最多 4 件，抽取面每 500 毫秒取一包 | bundled-conduits |
| `base:conduit_fluid` | 流体条 | 单档 | 每段 1,000 毫升，同线号同时只走一种液体，耐温中温 | bundled-conduits |
| `base:conduit_energy_t{0..7}` | 能量条 | t0 至 t7 | 等级与吞吐对应同档线缆的供电等级 | bundled-conduits |
| `base:conduit_signal` | 信号条 | 单档 | 传 0 至 15 的强度，不做运算 | bundled-conduits |
| `base:conduit_speed_kit` | 加速件 | 单档 | 抽取间隔减半，最多 2 个，即 125 毫秒 | bundled-conduits |

### 4.3 电缆（已登记，仅列出交界）

| id | 名称 | 档位 | 作用 | 来源篇 |
| --- | --- | --- | --- | --- |
| `base:cable_t{0..7}` | 电缆（已登记） | t0 至 t7 | 属于电力类别，本类只引用；能量条的等级与它对应 | bundled-conduits |

## 5. 搬运节点、面件与接驳

| id | 名称 | 档位 | 作用 | 来源篇 |
| --- | --- | --- | --- | --- |
| `base:hand_crank` | 手摇柄 | 起步 | 玩家右键一次让抽取管抽一包 | early-pipes |
| `base:clockwork_box` | 发条盒 | 一级 | 上满 20 圈，每秒释放一圈抽一包 | early-pipes |
| `base:small_driver` | 小型动力机 | 二级 | 接入能源，每秒抽一包，耗 2 单位 | early-pipes |
| `base:transfer_node` | 抽送节点 | 单档 | 贴在来源容器上，每 1,000 毫秒抽一包，维护有序目的地列表 | transfer-nodes |
| `base:transfer_boost_kit` | 提速件 | 单档 | 每个缩短 250 毫秒，最多 3 个 | transfer-nodes |
| `base:link_tab_item` | 物品接驳片 | 单档 | 贴在容器面上，同一接驳格最多 6 片，每 500 毫秒搬最多 4 件 | adjacent-transfer |
| `base:link_tab_fluid` | 流体接驳片 | 单档 | 每 500 毫秒搬最多 500 毫升 | adjacent-transfer |
| `base:cover_push_t{0..3}` | 推送件 | t0 至 t3 一至四级 | 推出或拉入相邻容器，每级速率加倍，一级 4 件每秒 | machine-covers |
| `base:cover_pump_t{0..3}` | 液泵件 | t0 至 t3 一至四级 | 推出或拉入相邻储罐，一级 1,000 毫升每秒 | machine-covers |
| `base:cover_meter` | 定量件 | 单档 | 补到、每次正好、保留三种模式，每次最多 16 件 | machine-covers |
| `base:cover_signal` | 信号件 | 单档 | 输出设备库存、进度或状态，强度 0 至 15 | machine-covers |
| `base:filter_card` | 过滤卡 | 单档 | 9 项白名单或黑名单，可插入接驳片与面件 | adjacent-transfer、machine-covers |

## 6. 调度管网与库存程序

| id | 名称 | 档位 | 作用 | 来源篇 |
| --- | --- | --- | --- | --- |
| `base:route_node` | 调度节点 | 单档 | 装在管段上面向一个容器，最多插 2 个模块 | routed-pipes |
| `base:route_mod_receive` | 收货模块 | 单档 | 接受指定或任意物品，带优先级 | routed-pipes |
| `base:route_mod_supply` | 供货模块 | 单档 | 把容器内物品提供给请求，可设白名单和保留量 | routed-pipes |
| `base:route_mod_maintain` | 维持模块 | 单档 | 让容器保持目标数量，扣除在途量后才补请求 | routed-pipes |
| `base:route_mod_desk` | 请求台模块 | 单档 | 玩家选物品和数量，向网络下单 | routed-pipes |
| `base:dispatch_console` | 调度台 | 单档 | 画流程图程序，每秒最多搬 128 件或 16,000 毫升 | inventory-programs |
| `base:dispatch_tap` | 挂线接头 | 单档 | 装在容器或机器上并命名、编组，供调度台指挥 | inventory-programs |
| `base:dispatch_line` | 挂线 | 单档 | 只传指令，总长不超过 64 格，一台调度台最多 16 个接头 | inventory-programs |

## 7. 同频与远程

| id | 名称 | 档位 | 作用 | 来源篇 |
| --- | --- | --- | --- | --- |
| `base:zone_relay` | 跨区中继 | 单档 | 同频与遥接口跨区使用，需两个区域各放一个，属 I4 | frequency-storage、remote-interface |
| `base:remote_port` | 遥接口 | 单档 | 绑定一个目标容器或储罐，每窗口最多 32 件或 4,000 毫升 | remote-interface |
| `base:locator_chip` | 定位芯片 | 单档 | 写入目标实体、区域、坐标与接入面，只定位不授权 | remote-interface |

## 8. 工具

| id | 名称 | 档位 | 作用 | 来源篇 |
| --- | --- | --- | --- | --- |
| `base:tool_wrench` | 物流扳手 | 单档 | 设置面件方向、旋转、拆装管件，拆下载货管件时按规则散落或封存 | early-pipes、machine-covers |
| `base:tool_probe` | 物流探针 | 单档 | 查看管线、线槽、调度节点的目的地列表、限速和等待原因 | transfer-nodes、routed-pipes |
| `base:tool_carry_hook` | 搬运钩 | 单档 | 把钢柜或散货桶连同内容封存成随身物品，持有时不能疾跑、只能拿一个 | bulk-barrels、tiered-chests |
| `base:tool_locator` | 定位器 | 单档 | 记录目标容器信息并写入定位芯片 | remote-interface |
| `base:tool_config_copy` | 配置拷贝器 | 单档 | 复制并粘贴面件、接驳片、线槽面的设置，减少逐个检查（设计隐含需求，待确认） | machine-covers、bundled-conduits |

## 9. 材料与组件（物流专用）

通用板材、齿轮、线等形态由材料提案（#24）声明，本类只列物流专用组件。

| id | 名称 | 档位 | 作用 | 来源篇 |
| --- | --- | --- | --- | --- |
| `base:part_chest_frame_t{0..3}` | 箱体框架 | t0 至 t3 | 各级箱子的主件，由对应金属板与木料合成 | tiered-chests |
| `base:part_tank_liner_t{0..2}` | 罐体衬层 | t0 至 t2 | 各级储罐的主件，决定耐温档 | tiered-tanks |
| `base:part_barrel_stave` | 桶板 | 单档 | 散货桶主件，木板与铁件合成 | bulk-barrels |
| `base:part_drawer_slide` | 抽屉滑轨 | 单档 | 抽屉柜、换算抽屉的主件 | drawers |
| `base:part_convert_core` | 换算芯 | 单档 | 换算抽屉的核心，保存比例与总数 | drawers |
| `base:part_spring` | 发条弹簧 | 单档 | 发条盒的储能件 | early-pipes |
| `base:part_extract_head` | 抽取头 | 单档 | 抽取管、抽送节点的取货机构 | early-pipes、transfer-nodes |
| `base:part_valve` | 分流阀芯 | 单档 | 分叉管、分拣管的出口选择件 | early-pipes |
| `base:part_mesh` | 滤网片 | 单档 | 筛管、过滤卡、限量管的筛选件 | transfer-nodes |
| `base:part_seal_ring` | 密封圈 | 单档 | 密封管、四路流体管、线槽的密封件 | pipes-by-material、bundled-conduits |
| `base:part_cover_core_t{0..3}` | 面件核心 | t0 至 t3 | 推送件与定量件的驱动核心，随级别增强 | machine-covers |
| `base:part_pump_core_t{0..3}` | 泵核心 | t0 至 t3 | 液泵件的驱动核心 | machine-covers |
| `base:part_link_tab` | 接驳片基件 | 单档 | 两种接驳片的共用基件 | adjacent-transfer |
| `base:part_route_chip` | 调度芯片 | 单档 | 调度节点与各模块的存储与路由芯片 | routed-pipes |
| `base:part_program_chip` | 程序芯片 | 单档 | 调度台的流程执行芯片 | inventory-programs |
| `base:part_freq_crystal` | 频率晶片 | 单档 | 同频箱与同频罐用于区分频码的晶片 | frequency-storage |
| `base:part_relay_antenna` | 中继天线 | 单档 | 跨区中继的核心件 | frequency-storage |
| `base:part_big_cell_core` | 海量存储核 | 单档 | 单品库与单液库的核心，随能级叠加 | mass-storage |

## 10. 装饰与功能方块

| id | 名称 | 档位 | 作用 | 来源篇 |
| --- | --- | --- | --- | --- |
| `base:label_plate` | 名牌 | 单档 | 贴在桶、抽屉、库的正面，显示自定义名称 | bulk-barrels、drawers |
| `base:gauge_window` | 液位窗 | 单档 | 嵌在储罐或单液库上，直接显示液位 | tiered-tanks |
| `base:pipe_bracket` | 管道支架 | 单档 | 固定管线的纯装饰件，不传输 | early-pipes |
| `base:conduit_cover` | 线槽护板 | 单档 | 遮住整束线槽的外观件，不改变连接 | bundled-conduits |

## 11. 由存储网络内容线程负责

下列篇目的完整内容清单（线缆与总线、控制器、终端、驱动器与存储盘、接口、供料口、处理器、工艺卡、隧道端点、随身终端、接入点等）由「实现数字存储网络全套内容」线程编写，本文不重复：`storage-network.md`、`autocrafting.md`、`fluid-network.md`、`recipe-to-pattern.md`、`remote-terminal.md`、`tunnel-manager.md`。与本文的交界如下。

| 交界 | 本文提供 | 存储网络线程提供 |
| --- | --- | --- |
| 外部存储接口 | 被接入的真实容器：箱、桶、抽屉柜、单品库、单液库、同频箱和同频罐 | 外部存储接口、隔离口的 id 与规则 |
| 封存的单品库 | 封存件的数据格式（第 1 节） | 驱动器识别封存件并当作只读单品盘 |
| 供料口与面件 | 推送件、定量件、液泵件（第 5 节） | 供料口；同一设备面二者不能共存 |
| 线缆与材料 | 能量条对应的 `base:cable_t{0..7}`（电力类别） | 存储网络专用线缆所需的导电线、绝缘皮、屏蔽箔等材料 |
| 跨区中继 | `base:zone_relay`（第 7 节） | 隧道、接入点不得重复定义中继 |
| 隧道与线槽 | 复合线槽（第 4.2 节） | 通道、物品、流体、能量隧道端点，两者各自独立 |
| 调度台读取网络库存 | 调度台只通过信号接收网络库存检测器的信号 | 网络库存检测器 |
| 诊断工具 | 物流探针只覆盖本类设备 | 网络诊断工具 |

## 数量汇总

按展开后的 id 数量统计，第 4 节不含引用电力类别的 `base:cable_t{0..7}` 共 8 条，仓库只计 1 条已登记 id。

| 节 | 内容 | 条目数 |
| --- | --- | ---: |
| 1 | 箱、桶、抽屉与海量存储 | 31 |
| 2 | 储罐 | 4 |
| 3 | 升级件 | 19 |
| 4 | 管道与线槽（4.1 共 62，4.2 共 13） | 75 |
| 5 | 搬运节点、面件与接驳 | 18 |
| 6 | 调度管网与库存程序 | 8 |
| 7 | 同频与远程 | 3 |
| 8 | 工具 | 5 |
| 9 | 物流专用材料与组件 | 29 |
| 10 | 装饰与功能方块 | 4 |
| 合计 | | 196 |

其中已登记的 id 共 19 个：`base:chest`、`base:tank`、`base:warehouse`、`base:pipe_t{0..7}`、`base:fluid_pipe_t{0..7}`，其余为本文新增。

## 12. 待补与交界备注

1. `base:warehouse` 已登记但没有任何设计篇对应，建议维护者决定它是并入 `base:barrel` 系，还是作为散货容器单独设计。
2. 物品形态（板、齿轮、线、铜片等）和材料的加工档、耐温档由材料提案（#24）声明，本类组件配方依赖这些形态，待材料提案确定后补全配方。
3. 密封物品管的服务时间在 `early-pipes.md` 的 #22 口径下与普通管不同，而 `pipes-by-material.md` 按加工档统一取值，二者的关系待维护者确认。
4. 线槽过滤件在参考机制里存在，但 `bundled-conduits.md` 没有写，本文暂未设此项。需要时在第 4.2 节补 `base:conduit_filter`。
5. 配置拷贝器（`base:tool_config_copy`）是为“外观即配置”之外的批量设置补的隐含需求，是否保留待确认。
6. 第 9 节组件的配方树、产线和每档材料要求，需在对应设备出现的成长阶段（I1 至 I4）补进配方数据，不在本文展开。
7. 抽送节点、调度节点、遥接口的各种升级件目前只有提速件与加速件，如需更多档位须先改设计篇。
8. 能量条的各档能级与电缆保持一一对应，若电力类别调整档数，第 4.2 节随之调整。
