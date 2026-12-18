# 电力类内容清单

**状态**　提案，待维护者确认。关联任务 #159。

本清单列出电力类设计（发电、储能、输电、监控）需要的全部内容：设备、结构部件、材料、组件、燃料与耗材、工具和装饰方块。它不是 1:1 复制任何参考，而是按本目录各篇的原创设计，逐篇核对后给出“我们需要的”完整清单，并补上设计隐含但没写出的必需内容（例如每档的变体、线缆各档、各形态材料、耗材）。每行的“来源篇”指出出处；来源写成“隐含（某篇）”的，是该篇没有明说、但实现或玩法必然需要的条目，需要维护者确认。

## 约定

- **ID**：全部形如 `base:xxx`，小写下划线，全局唯一。下表的“id”列省略了 `base:` 前缀。已登记的 id 原样沿用：`base:generator`、`base:battery`、`base:cable`、`base:cable_t0` 到 `base:cable_t7`、`base:tank`、`base:fluid_pipe_t0` 到 `_t7`、`base:water`、`base:ore_coal`。
- **档位后缀**：`_t0` 到 `_t9`。本类的档位就是能级 0 到 7，`_tN` 的 N 是该物的能级（结构类取其发电口或外壳的能级）。不分档的物品没有后缀，档位栏写“—”。材料矩阵里的档位栏是材料的加工档。
- **一行一个 id**：同类按档位成组，每档一行。口和材料形态用矩阵压缩，规则写在各节前面，数量按展开后的 id 计入汇总。
- **档位栏**：写一个数字表示该条目的能级，写“a–b”表示可用的能级范围，“—”表示不分档。
- **来源篇**：对应本目录文件名，材料、组件对应 `../industry-core/materials.md`。
- **数值**：只抄本目录各篇已经定下的数值，没有定下的写“待定”。

## 1. 发电机（单方块）

沿用已登记 id：`base:generator`。同一机型按档位成组，`_tN` 的 N 是它的能级。

| id | 名称 | 档位 | 一句话作用 | 来源篇 |
| --- | --- | --- | --- | --- |
| `generator` | 燃烧发电机 | 1 | 烧液体燃料，输出上限 30，效率 60%，首台电源（沿用已登记 id） | fuel-generators.md |
| `generator_t2` | 二级燃烧发电机 | 2 | 烧液体燃料，输出上限 90，效率 60% | fuel-generators.md |
| `gas_generator_t1` | 燃气发电机 | 1 | 烧气体燃料，输出上限 30，效率 60% | fuel-generators.md |
| `gas_generator_t2` | 二级燃气发电机 | 2 | 气体版的二级机型，输出上限 90 | 隐含（fuel-generators.md） |
| `steam_engine_t0` | 蒸汽机 | 0 | 每 4 毫升蒸汽换 1 单位，额定 10 单位/秒，手工时期唯一电源转换件 | steam-boilers.md |
| `incinerator_t1` | 焚烧炉 | 1 | 烧可燃废料，输出上限 30，效率 40%，每 10 份固体废料出 1 份灰 | waste-to-power.md |
| `solar_panel_t1` | 一级光伏板 | 1 | 峰值 6 单位/秒，白天发电，夜里为 0 | solar.md |
| `solar_panel_t2` | 二级光伏板 | 2 | 峰值 24 单位/秒，由 4 块一级板加控制板合成 | solar.md |
| `solar_panel_t3` | 三级光伏板 | 3 | 峰值 96 单位/秒，由 4 块二级板加控制板合成 | solar.md |
| `wind_hub` | 风机机舱 | 0–2 | 装转子叶片的风机本体，输出能级随叶片，高度、遮挡和天气决定出力 | kinetic-renewables.md |
| `waterwheel_t0` | 木水轮 | 0 | 每格流水 0.5 单位/秒，额定 4.5 | kinetic-renewables.md |
| `waterwheel_t1` | 金属水轮 | 1 | 每格流水 1.5 单位/秒，额定 13.5 | kinetic-renewables.md |
| `geothermal_well_t1` | 地热井 | 1 | 只能建在热源区上，固定输出 30，每处热源最多 4 口 | kinetic-renewables.md |
| `geothermal_vent` | 地热热源区 | — | 世界生成的稀有地形方块，不可合成，限制地热井选址 | 隐含（kinetic-renewables.md） |

## 2. 锅炉与蒸汽

蒸汽只是一种流体，锅炉负责产汽，蒸汽机或汽轮机负责转成能量。水沿用 `base:water`，冷凝水回到同一种水。

| id | 名称 | 档位 | 一句话作用 | 来源篇 |
| --- | --- | --- | --- | --- |
| `boiler_small_t0` | 小锅炉 | 0 | 单方块，额定产汽 20 毫升/秒，效率 50%，需 100 秒升温 | steam-boilers.md |
| `boiler_brick_controller_t2` | 砖砌锅炉控制器 | 2 | 大型结构控制器，2 至 9 块火箱，效率 75% | steam-boilers.md |
| `boiler_firebox_t2` | 锅炉火箱 | 2 | 砖砌锅炉的燃烧单元，每块满热度产汽 60 毫升/秒、燃料热功率 40 | steam-boilers.md |
| `boiler_water_tank_t2` | 锅炉水箱 | 2 | 砖砌锅炉的配套水箱，数量与火箱相等 | steam-boilers.md |
| `steam` | 蒸汽 | — | 流体，毫升计，锅炉产出，蒸汽机和汽轮机消耗 | steam-boilers.md |
| `steam_tank_t0` | 蒸汽罐 | 0 | 蒸汽专用储罐，初始容量 10,000 毫升；与通用储罐 `base:tank` 的关系见备注 | 隐含（steam-boilers.md） |

## 3. 大型结构：控制器与专用部件

大型结构的通用规则（控制器、外壳、口、失效暂停）由其他篇目负责。本节登记各电力结构自己的控制器和专用部件。通用外壳与能量口见下一节。

| id | 名称 | 档位 | 一句话作用 | 来源篇 |
| --- | --- | --- | --- | --- |
| `turbine_controller_t3` | 大型汽轮机控制器 | 3 | 大型结构控制器，装叶轮，按进汽阀和负载抽汽 | large-turbines.md |
| `turbine_steam_inlet_t3` | 汽轮机进汽口 | 3 | 蒸汽进入口，进汽罐缓冲，满罐时上游节流 | large-turbines.md |
| `turbine_condensate_outlet_t3` | 汽轮机冷凝水出口 | 3 | 每进 10 毫升汽排 9 毫升水，水仓满时少进汽 | large-turbines.md |
| `turbine_rotor_mount_t3` | 叶轮座 | 3 | 安装并更换叶轮的部件，更换同一时刻生效 | 隐含（large-turbines.md） |
| `steam_valve_t3` | 进汽阀 | 3 | 设定进汽量 0 至 1.5F，默认 F；可由界面调节的功能方块 | large-turbines.md |
| `combustion_chamber_controller_t3` | 大型燃烧室控制器 | 3 | 大型结构，液体、气体燃料，每个发电口 270，效率 80% | fuel-generators.md |
| `combustion_chamber_liner_t3` | 燃烧室内衬 | 3 | 大型燃烧室的耐热内衬方块 | 隐含（fuel-generators.md） |
| `incinerator_large_controller_t3` | 大型焚烧炉控制器 | 3 | 大型结构，每个发电口 270，效率 55% | waste-to-power.md |
| `incinerator_large_liner_t3` | 大型焚烧炉内衬 | 3 | 耐火砖内衬，沿用大型结构篇 | waste-to-power.md |
| `fission_core_controller_t3` | 裂变堆芯控制器 | 3 | 5×5 格子，发电口能级 3，堆壳容量 9,600 热 | fission-core.md |
| `fission_fuel_rod` | 裂变燃料棒 | 3 | 基础发电 20、发热 12，可满功率运行 7,200 秒 | fission-core.md |
| `fission_moderator` | 慢化块 | 3 | 相邻燃料棒发电加 25%，自身不发热 | fission-core.md |
| `fission_heat_sink` | 散热片 | 3 | 每秒最多吸收 10 热，不耗损 | fission-core.md |
| `fission_core_casing_t3` | 堆芯堆壳 | 3 | 承载 5×5 格子的外壳，热量累计在堆壳上 | fission-core.md |
| `fission_rod_port` | 燃料棒接口 | 3 | 物流存取燃料棒与乏燃料棒的接口 | 隐含（fission-core.md） |
| `enriched_reactor_controller_t4` | 富集燃料堆控制器 | 4 | 大型结构，3 个能级 4 发电口，共 2,430，按需燃烧 | enriched-fuel-reactor.md |
| `enriched_reactor_casing_t4` | 富集燃料堆堆壳 | 4 | 反应堆外壳方块 | enriched-fuel-reactor.md |
| `reactor_coolant_port_t4` | 冷却液口 | 4 | 每输出 100 单位耗 1 毫升冷却液 | enriched-fuel-reactor.md |
| `reactor_booster_port_t4` | 增益液口 | 4 | 可选，每毫升燃料多耗 0.1 毫升增益液，多发 50% | enriched-fuel-reactor.md |
| `reactor_waste_port_t4` | 废液口 | 4 | 排出惰性废液，废液仓满时燃烧受限 | enriched-fuel-reactor.md |
| `fusion_ring_controller_t5` | 一代聚变环控制器 | 5 | 启动能量 2,000,000，缓冲 2,200,000，维持 2,000 | fusion.md |
| `fusion_ring_controller_t6` | 二代聚变环控制器 | 6 | 启动能量 20,000,000，缓冲 22,000,000，维持 6,000 | fusion.md |
| `fusion_ring_controller_t7` | 三代聚变环控制器 | 7 | 启动能量 200,000,000，缓冲 220,000,000，维持 18,000 | fusion.md |
| `fusion_ring_segment_t5` | 一代环体段 | 5 | 环形结构的主体方块 | fusion.md |
| `fusion_ring_segment_t6` | 二代环体段 | 6 | 同上，二代 | fusion.md |
| `fusion_ring_segment_t7` | 三代环体段 | 7 | 同上，三代 | fusion.md |
| `fusion_magnet_t5` | 一代约束磁体 | 5 | 环形结构的约束部件，由超导线圈制成 | 隐含（fusion.md） |
| `fusion_magnet_t6` | 二代约束磁体 | 6 | 同上，二代 | 隐含（fusion.md） |
| `fusion_magnet_t7` | 三代约束磁体 | 7 | 同上，三代 | 隐含（fusion.md） |
| `fusion_fuel_port_t5` | 聚变料入口 | 5–7 | 输入甲、乙两种聚变料的流体口 | fusion.md |
| `fusion_plasma_port_t5` | 等离子出口 | 5–7 | 输出高温等离子的流体口 | fusion.md |
| `plasma_turbine_controller_t5` | 等离子涡轮控制器 | 5 | 发电口宽 2，上限 4,860，每毫升等离子值 800，效率 90% | fusion.md |
| `plasma_turbine_casing_t5` | 等离子涡轮外壳 | 5 | 等离子涡轮的外壳方块 | 隐含（fusion.md） |
| `pumped_station_controller_t2` | 抽水蓄能站控制器 | 2 | 记录上水库水量、高差和储能，往返效率可显示 | pumped-storage.md |
| `pump_unit_t2` | 抽水机组 | 2 | 能量口上限 90，效率 80%，耗 90 存 72 | pumped-storage.md |
| `turbine_unit_t2` | 水轮发电机组 | 2 | 能量口上限 90，效率 90%，取 100 出 90 | pumped-storage.md |
| `pump_unit_large_t4` | 大型抽水机组 | 4 | 能量口上限 810，效率 85% | pumped-storage.md |
| `turbine_unit_large_t4` | 大型水轮发电机组 | 4 | 能量口上限 810，效率 92% | pumped-storage.md |
| `reservoir_gauge` | 水库水位计 | — | 贴在上水库边缘，显示水量、高差、储能和最大储能 | pumped-storage.md |
| `reservoir_intake` | 下水源取水口 | — | 标记下水源水面，计算高差 | 隐含（pumped-storage.md） |
| `dam_wall_block` | 坝体方块 | — | 围出上水库的结构方块，水面仅作显示不溢出 | 隐含（pumped-storage.md） |
| `storage_array_controller` | 储能阵列控制器 | 3–7 | 大型结构控制器，所有单元共用一个能量池 | energy-storage.md |
| `array_cell_t3` | 一代储能单元 | 3 | 容量 2,000,000，自放电 1 单位/秒，最低外壳等级 3 | energy-storage.md |
| `array_cell_t5` | 二代储能单元 | 5 | 容量 20,000,000，自放电 5 单位/秒，最低外壳等级 5 | energy-storage.md |
| `array_cell_t7` | 三代储能单元 | 7 | 容量 200,000,000，自放电 20 单位/秒，最低外壳等级 7 | energy-storage.md |

## 4. 通用外壳与能量口

外壳按能级 0 至 7 各一种。能量口按能级 1 至 7、宽度 1、2、4 组合，id 规则 `base:energy_port_t{能级}_w{宽度}`。能级 0 的设备用设备自带的口，不单列能量口。

| id | 名称 | 档位 | 一句话作用 | 来源篇 |
| --- | --- | --- | --- | --- |
| `structure_shell_t0` | 0 级结构外壳 | 0 | 大型电力结构的通用外壳，等级限制可装的储能单元和部件 | 隐含（energy-storage.md） |
| `structure_shell_t1` | 1 级结构外壳 | 1 | 大型电力结构的通用外壳，等级限制可装的储能单元和部件 | 隐含（energy-storage.md） |
| `structure_shell_t2` | 2 级结构外壳 | 2 | 大型电力结构的通用外壳，等级限制可装的储能单元和部件 | 隐含（energy-storage.md） |
| `structure_shell_t3` | 3 级结构外壳 | 3 | 大型电力结构的通用外壳，等级限制可装的储能单元和部件 | energy-storage.md |
| `structure_shell_t4` | 4 级结构外壳 | 4 | 大型电力结构的通用外壳，等级限制可装的储能单元和部件 | 隐含（energy-storage.md） |
| `structure_shell_t5` | 5 级结构外壳 | 5 | 大型电力结构的通用外壳，等级限制可装的储能单元和部件 | energy-storage.md |
| `structure_shell_t6` | 6 级结构外壳 | 6 | 大型电力结构的通用外壳，等级限制可装的储能单元和部件 | 隐含（energy-storage.md） |
| `structure_shell_t7` | 7 级结构外壳 | 7 | 大型电力结构的通用外壳，等级限制可装的储能单元和部件 | energy-storage.md |
| `energy_port_t1_w1` | 1 级能量口（宽 1） | 1 | 输送上限 = 该级额定功率 × 1，只连一个电网段 | README.md |
| `energy_port_t1_w2` | 1 级能量口（宽 2） | 1 | 输送上限 = 该级额定功率 × 2，只连一个电网段 | long-range-transmission.md |
| `energy_port_t1_w4` | 1 级能量口（宽 4） | 1 | 输送上限 = 该级额定功率 × 4，只连一个电网段 | long-range-transmission.md |
| `energy_port_t2_w1` | 2 级能量口（宽 1） | 2 | 输送上限 = 该级额定功率 × 1，只连一个电网段 | README.md |
| `energy_port_t2_w2` | 2 级能量口（宽 2） | 2 | 输送上限 = 该级额定功率 × 2，只连一个电网段 | long-range-transmission.md |
| `energy_port_t2_w4` | 2 级能量口（宽 4） | 2 | 输送上限 = 该级额定功率 × 4，只连一个电网段 | long-range-transmission.md |
| `energy_port_t3_w1` | 3 级能量口（宽 1） | 3 | 输送上限 = 该级额定功率 × 1，只连一个电网段 | README.md |
| `energy_port_t3_w2` | 3 级能量口（宽 2） | 3 | 输送上限 = 该级额定功率 × 2，只连一个电网段 | long-range-transmission.md |
| `energy_port_t3_w4` | 3 级能量口（宽 4） | 3 | 输送上限 = 该级额定功率 × 4，只连一个电网段 | long-range-transmission.md |
| `energy_port_t4_w1` | 4 级能量口（宽 1） | 4 | 输送上限 = 该级额定功率 × 1，只连一个电网段 | README.md |
| `energy_port_t4_w2` | 4 级能量口（宽 2） | 4 | 输送上限 = 该级额定功率 × 2，只连一个电网段 | long-range-transmission.md |
| `energy_port_t4_w4` | 4 级能量口（宽 4） | 4 | 输送上限 = 该级额定功率 × 4，只连一个电网段 | long-range-transmission.md |
| `energy_port_t5_w1` | 5 级能量口（宽 1） | 5 | 输送上限 = 该级额定功率 × 1，只连一个电网段 | README.md |
| `energy_port_t5_w2` | 5 级能量口（宽 2） | 5 | 输送上限 = 该级额定功率 × 2，只连一个电网段 | long-range-transmission.md |
| `energy_port_t5_w4` | 5 级能量口（宽 4） | 5 | 输送上限 = 该级额定功率 × 4，只连一个电网段 | long-range-transmission.md |
| `energy_port_t6_w1` | 6 级能量口（宽 1） | 6 | 输送上限 = 该级额定功率 × 1，只连一个电网段 | README.md |
| `energy_port_t6_w2` | 6 级能量口（宽 2） | 6 | 输送上限 = 该级额定功率 × 2，只连一个电网段 | long-range-transmission.md |
| `energy_port_t6_w4` | 6 级能量口（宽 4） | 6 | 输送上限 = 该级额定功率 × 4，只连一个电网段 | long-range-transmission.md |
| `energy_port_t7_w1` | 7 级能量口（宽 1） | 7 | 输送上限 = 该级额定功率 × 1，只连一个电网段 | README.md |
| `energy_port_t7_w2` | 7 级能量口（宽 2） | 7 | 输送上限 = 该级额定功率 × 2，只连一个电网段 | long-range-transmission.md |
| `energy_port_t7_w4` | 7 级能量口（宽 4） | 7 | 输送上限 = 该级额定功率 × 4，只连一个电网段 | long-range-transmission.md |

## 5. 叶轮与叶片

叶轮和叶片是会磨损的消耗件。叶轮寿命耗尽后效率减半，不停机；叶片遇强风自动顺桨，不损坏。

| id | 名称 | 档位 | 一句话作用 | 来源篇 |
| --- | --- | --- | --- | --- |
| `turbine_rotor_iron` | 铁叶轮 | 2 | 最佳流量 200，峰值效率 70%，寿命 20 小时 | large-turbines.md |
| `turbine_rotor_steel` | 钢叶轮 | 3 | 最佳流量 400，峰值效率 80%，寿命 40 小时 | large-turbines.md |
| `turbine_rotor_titanium` | 钛合金叶轮 | 4 | 最佳流量 800，峰值效率 85%，寿命 80 小时 | large-turbines.md |
| `turbine_rotor_refractory` | 难熔合金叶轮 | 5 | 最佳流量 1,600，峰值效率 90%，寿命 160 小时 | large-turbines.md |
| `blade_wood` | 木叶片 | 0 | 风机叶片，额定 8，空域半径 4 | kinetic-renewables.md |
| `blade_metal` | 金属叶片 | 1 | 风机叶片，额定 24，空域半径 6 | kinetic-renewables.md |
| `blade_composite` | 复合叶片 | 2 | 风机叶片，额定 72，空域半径 8 | kinetic-renewables.md |
| `wind_tower_segment` | 风机塔架段 | — | 抬高机舱以提高高度项，也是视觉塔身 | 隐含（kinetic-renewables.md） |

## 6. 储能

大型储能阵列见“大型结构”一节。本节是单方块储能、手持电池和配方部件。

| id | 名称 | 档位 | 一句话作用 | 来源篇 |
| --- | --- | --- | --- | --- |
| `battery` | 一级储能柜 | 1 | 容量 50,000，能量口宽 1（沿用已登记 id） | energy-storage.md |
| `battery_t2` | 二级储能柜 | 2 | 容量 400,000，能量口宽 1 | energy-storage.md |
| `battery_t3` | 三级储能柜 | 3 | 容量 3,000,000，能量口宽 2 | energy-storage.md |
| `battery_charge_slot` | 储能柜充电槽 | — | 柜内插槽，给手持电池从柜内存量充电，不占能量口 | energy-storage.md |
| `cell_t1` | 一级电池 | 1 | 手持电池，容量 2,000 | energy-storage.md |
| `cell_t2` | 二级电池 | 2 | 手持电池，容量 16,000 | energy-storage.md |
| `cell_t3` | 三级电池 | 3 | 手持电池，容量 120,000 | energy-storage.md |
| `battery_pack_t1` | 一级电池组 | 1 | 储能柜配方部件，一级柜用 4 个 | energy-storage.md |
| `battery_pack_t2` | 二级电池组 | 2 | 储能柜配方部件，二级柜用 8 个 | energy-storage.md |
| `capacitor_pack_t3` | 三级电容组 | 3 | 三级储能柜配方部件，用 8 个 | energy-storage.md |
| `charge_priority_controller` | 出力优先级调节器 | — | 给单个电源或储能设置出力优先级，默认值见储能篇 | 隐含（energy-storage.md） |

## 7. 变压、线缆与长距离输电

线缆 id 沿用已登记的 `base:cable_t0` 到 `base:cable_t7`。并排铺 2 根或 4 根是放置方式，不是新物品。流体管道 `base:fluid_pipe_t0` 到 `_t7` 归化工和物流类。

| id | 名称 | 档位 | 一句话作用 | 来源篇 |
| --- | --- | --- | --- | --- |
| `cable_t0` | 细线缆 | 0 | 额定能级 0 的线缆，容量待定（沿用已登记 id） | 隐含（grid-transmission.md） |
| `cable_t1` | 粗铜线 | 1 | 容量 60，导电金属线 2 根加绝缘层 | grid-transmission.md |
| `cable_t2` | 包覆铝线 | 2 | 容量 240，导电金属线 2 根加聚合物板 | grid-transmission.md |
| `cable_t3` | 合金线 | 3 | 容量 900，高导合金线 4 根加聚合物管 | grid-transmission.md |
| `cable_t4` | 高压合金线 | 4 | 额定能级 4 的线缆，容量待定（沿用已登记 id） | 隐含（grid-transmission.md） |
| `cable_t5` | 超导线 | 5 | 容量 9,000，超导线芯加冷却套 | grid-transmission.md |
| `cable_t6` | 低温超导线 | 6 | 额定能级 6 的线缆，容量待定（沿用已登记 id） | 隐含（grid-transmission.md） |
| `cable_t7` | 高能超导线 | 7 | 额定能级 7 的线缆，容量待定（沿用已登记 id） | 隐含（grid-transmission.md） |
| `cable` | 通用线缆 | 0 | 已登记的旧名，等同 `base:cable_t0`，作为别名保留 | 隐含（grid-transmission.md） |
| `transformer_t1` | 1→0 变压器 | 1 | 连接第 1 级与第 0 级两个段，高侧宽 1、低侧宽 4，容量按高侧额定功率，双向无损 | grid-transmission.md |
| `transformer_t2` | 2→1 变压器 | 2 | 连接第 2 级与第 1 级两个段，高侧宽 1、低侧宽 4，容量按高侧额定功率，双向无损 | grid-transmission.md |
| `transformer_t3` | 3→2 变压器 | 3 | 连接第 3 级与第 2 级两个段，高侧宽 1、低侧宽 4，容量按高侧额定功率，双向无损 | grid-transmission.md |
| `transformer_t4` | 4→3 变压器 | 4 | 连接第 4 级与第 3 级两个段，高侧宽 1、低侧宽 4，容量按高侧额定功率，双向无损 | grid-transmission.md |
| `transformer_t5` | 5→4 变压器 | 5 | 连接第 5 级与第 4 级两个段，高侧宽 1、低侧宽 4，容量按高侧额定功率，双向无损 | grid-transmission.md |
| `transformer_t6` | 6→5 变压器 | 6 | 连接第 6 级与第 5 级两个段，高侧宽 1、低侧宽 4，容量按高侧额定功率，双向无损 | grid-transmission.md |
| `transformer_t7` | 7→6 变压器 | 7 | 连接第 7 级与第 6 级两个段，高侧宽 1、低侧宽 4，容量按高侧额定功率，双向无损 | grid-transmission.md |
| `busbar_t4` | 一级母线 | 4 | 容量 3,000，不分能级，只能经端站接入 | long-range-transmission.md |
| `busbar_t6` | 二级母线 | 6 | 容量 30,000 | long-range-transmission.md |
| `busbar_t7` | 三级母线 | 7 | 容量 300,000 | long-range-transmission.md |
| `busbar_terminal_t1` | 1 级母线端站 | 1 | 一侧接能级 1 的段（上限为额定功率 × 4），另一侧接母线，兼做变压 | long-range-transmission.md |
| `busbar_terminal_t2` | 2 级母线端站 | 2 | 一侧接能级 2 的段（上限为额定功率 × 4），另一侧接母线，兼做变压 | long-range-transmission.md |
| `busbar_terminal_t3` | 3 级母线端站 | 3 | 一侧接能级 3 的段（上限为额定功率 × 4），另一侧接母线，兼做变压 | long-range-transmission.md |
| `busbar_terminal_t4` | 4 级母线端站 | 4 | 一侧接能级 4 的段（上限为额定功率 × 4），另一侧接母线，兼做变压 | long-range-transmission.md |
| `busbar_terminal_t5` | 5 级母线端站 | 5 | 一侧接能级 5 的段（上限为额定功率 × 4），另一侧接母线，兼做变压 | long-range-transmission.md |
| `busbar_terminal_t6` | 6 级母线端站 | 6 | 一侧接能级 6 的段（上限为额定功率 × 4），另一侧接母线，兼做变压 | long-range-transmission.md |
| `busbar_terminal_t7` | 7 级母线端站 | 7 | 一侧接能级 7 的段（上限为额定功率 × 4），另一侧接母线，兼做变压 | long-range-transmission.md |
| `busbar_relay_t4` | 一级母线中继塔 | 4 | 每段最长 64 格，中继塔处可转向和分支 | long-range-transmission.md |
| `busbar_relay_t6` | 二级母线中继塔 | 6 | 同上，二级 | long-range-transmission.md |
| `busbar_relay_t7` | 三级母线中继塔 | 7 | 同上，三级 | long-range-transmission.md |
| `remote_station` | 远程输电站 | — | 成对使用，容量 10,000，每端固定自耗 200 单位/秒，双向 | long-range-transmission.md |
| `cable_support` | 线缆支架 | — | 把线缆架空固定的支撑方块，无电气作用 | 隐含（grid-transmission.md） |
| `cable_junction` | 线缆分线盒 | — | 一格内分支和并排多根同种线，容量按根数相加 | 隐含（grid-transmission.md） |

## 8. 监控与仪表

读数来自同一个只读查询接口，不需要传感器套件。统计窗口（10 秒、1 分钟、10 分钟、1 小时）是界面功能，不是物品。

| id | 名称 | 档位 | 一句话作用 | 来源篇 |
| --- | --- | --- | --- | --- |
| `readout_plate` | 读数牌 | 0 | 贴在设备或线缆上显示 1 个读数，随首台发电机解锁 | power-monitoring.md |
| `info_screen` | 信息屏 | 2 | 可拼接屏幕，从基地对象列表挑多个对象的多个读数 | power-monitoring.md |
| `threshold_switch` | 阈值开关 | 2 | 读数越过上下阈值时输出控制信号，带回差 | power-monitoring.md |
| `grid_meter` | 电网计量表 | 1 | 串在线路中，直接显示通过功率与窗口累计，读数牌的线缆专用形态 | 隐含（power-monitoring.md） |
| `alarm_lamp` | 报警灯 | 1 | 由控制信号驱动，显示等待原因或越限 | 隐含（power-monitoring.md） |
| `alarm_horn` | 报警蜂鸣器 | 1 | 由控制信号驱动的声音报警 | 隐含（power-monitoring.md） |
| `signal_cable` | 信号线 | 1 | 把阈值开关的信号送到被控设备；具体规则在逻辑与控制篇 | 隐含（power-monitoring.md） |

## 9. 燃料与耗材

热值按“每份或每 100 毫升”记。界面统一换算成“在当前发电机里能发多少单位”。

| id | 名称 | 档位 | 一句话作用 | 来源篇 |
| --- | --- | --- | --- | --- |
| `firewood` | 木柴 | — | 固体燃料，热值 300/份 | fuel-generators.md |
| `charcoal` | 木炭 | — | 固体燃料，热值 800/份 | fuel-generators.md |
| `coal` | 煤 | — | 固体燃料，热值 1,000/份（矿方块沿用 `base:ore_coal`） | fuel-generators.md |
| `coke` | 焦炭 | — | 固体燃料，热值 1,600/份，焦炉另出焦油 | fuel-generators.md |
| `plant_oil` | 植物油 | — | 液体燃料，热值 200/100 毫升 | fuel-generators.md |
| `light_oil` | 轻油 | — | 液体燃料，热值 600/100 毫升 | fuel-generators.md |
| `refined_fuel` | 精制燃料 | — | 液体燃料，热值 1,800/100 毫升 | fuel-generators.md |
| `fuel_gas` | 可燃气 | — | 气体燃料，热值 300/100 毫升 | fuel-generators.md |
| `high_energy_fuel` | 高能燃料 | 4 | 液体燃料，热值 4,000/100 毫升，能级 4 化工产物 | fuel-generators.md |
| `sawdust` | 木屑 | — | 可燃废料，热值 50/份 | waste-to-power.md |
| `straw` | 秸秆 | — | 可燃废料，热值 80/份 | waste-to-power.md |
| `tar_residue` | 焦油渣 | — | 可燃废料，热值 300/份 | waste-to-power.md |
| `plastic_scrap` | 塑料边角 | — | 可燃废料，热值 600/份 | waste-to-power.md |
| `waste_solvent` | 废溶剂 | — | 可燃废料，热值 200/100 毫升 | waste-to-power.md |
| `ash` | 灰 | — | 焚烧产物，每 10 份固体废料 1 份，可用于肥料或建材 | waste-to-power.md |
| `enriched_fuel_t1` | 一号富集液 | 4 | 每毫升 600 单位 | enriched-fuel-reactor.md |
| `enriched_fuel_t2` | 二号富集液 | 4 | 每毫升 1,800 单位 | enriched-fuel-reactor.md |
| `enriched_fuel_t3` | 三号富集液 | 4 | 每毫升 5,400 单位 | enriched-fuel-reactor.md |
| `enriched_fuel_t4` | 四号富集液 | 4 | 每毫升 16,200 单位，需聚变产物 | enriched-fuel-reactor.md |
| `reactor_coolant` | 堆用冷却液 | — | 每输出 100 单位耗 1 毫升 | enriched-fuel-reactor.md |
| `reactor_booster` | 增益液 | — | 可选，多发 50% | enriched-fuel-reactor.md |
| `inert_waste_liquid` | 惰性废液 | — | 富集燃料堆产物，每毫升燃料产 1 毫升 | enriched-fuel-reactor.md |
| `fusion_feed_a` | 甲聚变料 | 5 | 聚变环原料，来自化工篇 | fusion.md |
| `fusion_feed_b` | 乙聚变料 | 5 | 聚变环原料，来自化工篇 | fusion.md |
| `hot_plasma` | 高温等离子 | 5 | 聚变环产物，等离子涡轮每毫升 800 单位 | fusion.md |
| `cooled_plasma` | 冷却等离子 | 5 | 涡轮排出，可再加热或作工艺热源 | fusion.md |
| `fission_rod_fresh` | 新燃料棒 | 3 | 裂变燃料棒的物品形态，满功率可用 7,200 秒 | 隐含（fission-core.md） |
| `fission_rod_spent` | 乏燃料棒 | 3 | 耗尽后留在格子里，交化工篇再处理 | fission-core.md |
| `brick` | 砖 | — | 小锅炉和锅炉配方用 | steam-boilers.md |
| `firebrick` | 耐火砖 | — | 焚烧炉和大型内衬配方用 | waste-to-power.md |
| `coolant_loop_fluid` | 工艺冷却液 | — | 聚变和反应堆部件的冷却套用液，化工篇确定 | 隐含（fusion.md） |

## 10. 组件

组件的完整定义在材料与组件篇，这里按档位登记电力配方用到的全部档位。档位 0 至 7 各一种，id 规则 `base:{组件}_t{档位}`。

| id | 名称 | 档位 | 一句话作用 | 来源篇 |
| --- | --- | --- | --- | --- |
| `machine_hull_t0` | 0 级机壳 | 0 | 设备外壳，决定设备能级（供电等级上限） | industry-core/materials.md |
| `machine_hull_t1` | 1 级机壳 | 1 | 设备外壳，决定设备能级（供电等级上限） | industry-core/materials.md |
| `machine_hull_t2` | 2 级机壳 | 2 | 设备外壳，决定设备能级（供电等级上限） | industry-core/materials.md |
| `machine_hull_t3` | 3 级机壳 | 3 | 设备外壳，决定设备能级（供电等级上限） | industry-core/materials.md |
| `machine_hull_t4` | 4 级机壳 | 4 | 设备外壳，决定设备能级（供电等级上限） | industry-core/materials.md |
| `machine_hull_t5` | 5 级机壳 | 5 | 设备外壳，决定设备能级（供电等级上限） | industry-core/materials.md |
| `machine_hull_t6` | 6 级机壳 | 6 | 设备外壳，决定设备能级（供电等级上限） | industry-core/materials.md |
| `machine_hull_t7` | 7 级机壳 | 7 | 设备外壳，决定设备能级（供电等级上限） | industry-core/materials.md |
| `drive_unit_t0` | 0 级驱动件 | 0 | 旋转动力，高一级时解锁超频档 | industry-core/materials.md |
| `drive_unit_t1` | 1 级驱动件 | 1 | 旋转动力，高一级时解锁超频档 | industry-core/materials.md |
| `drive_unit_t2` | 2 级驱动件 | 2 | 旋转动力，高一级时解锁超频档 | industry-core/materials.md |
| `drive_unit_t3` | 3 级驱动件 | 3 | 旋转动力，高一级时解锁超频档 | industry-core/materials.md |
| `drive_unit_t4` | 4 级驱动件 | 4 | 旋转动力，高一级时解锁超频档 | industry-core/materials.md |
| `drive_unit_t5` | 5 级驱动件 | 5 | 旋转动力，高一级时解锁超频档 | industry-core/materials.md |
| `drive_unit_t6` | 6 级驱动件 | 6 | 旋转动力，高一级时解锁超频档 | industry-core/materials.md |
| `drive_unit_t7` | 7 级驱动件 | 7 | 旋转动力，高一级时解锁超频档 | industry-core/materials.md |
| `fluid_unit_t0` | 0 级流体件 | 0 | 泵送，决定流体口吞吐，发电机和泵用 | industry-core/materials.md |
| `fluid_unit_t1` | 1 级流体件 | 1 | 泵送，决定流体口吞吐，发电机和泵用 | industry-core/materials.md |
| `fluid_unit_t2` | 2 级流体件 | 2 | 泵送，决定流体口吞吐，发电机和泵用 | industry-core/materials.md |
| `fluid_unit_t3` | 3 级流体件 | 3 | 泵送，决定流体口吞吐，发电机和泵用 | industry-core/materials.md |
| `fluid_unit_t4` | 4 级流体件 | 4 | 泵送，决定流体口吞吐，发电机和泵用 | industry-core/materials.md |
| `fluid_unit_t5` | 5 级流体件 | 5 | 泵送，决定流体口吞吐，发电机和泵用 | industry-core/materials.md |
| `fluid_unit_t6` | 6 级流体件 | 6 | 泵送，决定流体口吞吐，发电机和泵用 | industry-core/materials.md |
| `fluid_unit_t7` | 7 级流体件 | 7 | 泵送，决定流体口吞吐，发电机和泵用 | industry-core/materials.md |
| `control_board_t0` | 0 级控制板 | 0 | 决定并行工位，光伏高级板合成用 | industry-core/materials.md |
| `control_board_t1` | 1 级控制板 | 1 | 决定并行工位，光伏高级板合成用 | industry-core/materials.md |
| `control_board_t2` | 2 级控制板 | 2 | 决定并行工位，光伏高级板合成用 | industry-core/materials.md |
| `control_board_t3` | 3 级控制板 | 3 | 决定并行工位，光伏高级板合成用 | industry-core/materials.md |
| `control_board_t4` | 4 级控制板 | 4 | 决定并行工位，光伏高级板合成用 | industry-core/materials.md |
| `control_board_t5` | 5 级控制板 | 5 | 决定并行工位，光伏高级板合成用 | industry-core/materials.md |
| `control_board_t6` | 6 级控制板 | 6 | 决定并行工位，光伏高级板合成用 | industry-core/materials.md |
| `control_board_t7` | 7 级控制板 | 7 | 决定并行工位，光伏高级板合成用 | industry-core/materials.md |
| `insulation_layer` | 绝缘层 | 1 | 一级粗铜线的包覆 | grid-transmission.md |
| `cooling_jacket` | 冷却套 | 5 | 超导线的低温外套 | grid-transmission.md |
| `superconductor_core` | 超导线芯 | 5 | 超导线内芯 | grid-transmission.md |

## 11. 材料与形态（矩阵）

材料和形态的完整定义在材料与组件篇，这里只登记电力配方用到的材料。id 规则 `base:{材料}_{形态}`，形态后缀固定：`dust` 粉、`fines` 碎粉、`ingot` 锭、`plate` 板、`rod` 杆、`wire` 线、`gear` 齿轮、`tube` 管、`molten` 熔融。晶体类用 `block` 晶块、`slice` 切片。形态由类别推导：金属 9 种，聚合物 5 种（粉、碎粉、板、管、熔融），晶体 5 种（粉、碎粉、晶块、切片、杆）。

| 材料 id 前缀 | 名称 | 类别 | 加工档 | 形态数 | 主要电力用途 |
| --- | --- | --- | ---: | ---: | --- |
| `iron_*` | 铁 | 金属 | 2 | 9 | 铁叶轮、机壳 |
| `copper_*` | 铜 | 金属 | 1 | 9 | 粗铜线、导电金属线 |
| `aluminum_*` | 铝 | 金属 | 2 | 9 | 包覆铝线 |
| `steel_*` | 钢 | 金属 | 3 | 9 | 钢叶轮、结构外壳 |
| `titanium_alloy_*` | 钛合金 | 金属 | 4 | 9 | 钛合金叶轮 |
| `refractory_alloy_*` | 难熔合金 | 金属 | 5 | 9 | 难熔合金叶轮、聚变部件 |
| `conductor_alloy_*` | 高导合金 | 金属 | 3 | 9 | 合金线 |
| `superconductor_*` | 超导合金 | 金属 | 5 | 9 | 超导线、约束磁体 |
| `polymer_*` | 聚合物 | 聚合物 | 1 | 5 | 包覆、聚合物板、聚合物管 |
| `solar_crystal_*` | 光伏晶体 | 晶体 | 1 | 5 | 光伏板的晶体切片 |

共 82 个 id，展开后列在汇总里。加工档和用途是本类的需求，材料表的属性以材料篇为准。

## 12. 工具

电力类自己的手持工具。通用采集工具归工具类。

| id | 名称 | 档位 | 一句话作用 | 来源篇 |
| --- | --- | --- | --- | --- |
| `grid_scanner` | 电网扫描仪 | 1 | 手持，显示线缆已用/容量、电网段能级和瓶颈位置，对应扫描视图 | grid-transmission.md |
| `cable_cutter` | 线缆钳 | 0 | 拆线、切分电网段 | 隐含（grid-transmission.md） |
| `wrench` | 扳手 | 0 | 旋转设备朝向，调整能量口方向与配置 | 隐含（grid-transmission.md） |
| `rod_tongs` | 燃料棒夹钳 | 3 | 取放燃料棒和乏燃料棒 | 隐含（fission-core.md） |
| `rotor_puller` | 叶轮拆装器 | 2 | 更换叶轮和叶片 | 隐含（large-turbines.md） |
| `gauge_probe` | 读数探针 | 1 | 手持查询任一设备的读数和等待原因，不需要放读数牌 | 隐含（power-monitoring.md） |

## 13. 装饰与功能方块

纯装饰方块不参与电网。

| id | 名称 | 档位 | 一句话作用 | 来源篇 |
| --- | --- | --- | --- | --- |
| `control_console` | 控制台 | — | 装饰，一面墙的仪表台 | 隐含（power-monitoring.md） |
| `chimney` | 烟囱 | — | 装饰，锅炉与焚烧炉排烟 | 隐含（steam-boilers.md） |
| `cooling_tower` | 冷却塔块 | — | 装饰，反应堆与聚变环旁 | 隐含（enriched-fuel-reactor.md） |
| `insulator` | 绝缘子 | — | 装饰，架空线缆与母线的支点 | 隐含（long-range-transmission.md） |
| `warning_sign` | 警示牌 | — | 装饰，标识高能区域 | 隐含（power-monitoring.md） |
| `grid_label` | 电网标牌 | — | 手写标签，标记电网段名称，读数牌可显示 | 隐含（power-monitoring.md） |
| `solar_mount` | 光伏支架 | — | 装饰与支撑，保证板上方无遮挡 | 隐含（solar.md） |
| `indicator_lamp` | 指示灯 | 1 | 功能方块，有电发光，可作为简单的电网状态指示 | 隐含（power-monitoring.md） |

## 数量汇总

| 节 | 条目数 |
| --- | ---: |
| 发电机（单方块） | 14 |
| 锅炉与蒸汽 | 6 |
| 大型结构：控制器与专用部件 | 45 |
| 通用外壳与能量口 | 29 |
| 叶轮与叶片 | 8 |
| 储能 | 11 |
| 变压、线缆与长距离输电 | 32 |
| 监控与仪表 | 7 |
| 燃料与耗材 | 31 |
| 组件 | 35 |
| 材料与形态（矩阵展开） | 82 |
| 工具 | 6 |
| 装饰与功能方块 | 8 |
| **合计** | **314** |

## 待补与其他类的交界

- **材料与组件**：本类只登记电力配方用到的材料、形态和组件档位。材料的属性、手工与机器路线、损耗和碎粉返还以材料篇为准，合并时以材料类的清单为准，重复的 id 保留一份。
- **大型结构通用部件**：结构外壳、能量口按本类登记，控制器的通用规则和失效暂停归大型结构篇。若结构类另有外壳 id，需合并。
- **化工与流体**：蒸汽、冷却液、增益液、聚变料、等离子和各种燃料流体在这里按电力需求登记。分馏、精制、聚变料配方和流体管道 `base:fluid_pipe_t0` 到 `_t7`、储罐 `base:tank` 归化工和物流类。蒸汽罐 `steam_tank_t0` 是否独立于通用储罐，待确认。
- **逻辑与控制**：阈值开关的信号线和接收规则归逻辑与控制篇，这里只登记方块。
- **终局**：分层储能塔归 `../endgame/energy-vault.md`，不在本清单内。
- **世界生成**：地热热源区是世界方块，分布归区域与地形篇。
- **线缆容量待定**：能级 0、4、6、7 的线缆容量设计没有写，需要补。
- **叶轮寿命与叶片磨损**：叶轮、叶片是否有物品耐久条，以及更换工具，待确认。
- **隐含条目**：来源标“隐含”的条目共 45 个，需要维护者逐项确认是否保留。
- **可选扩展**：线损、电流和过载损毁不在基础规则内，若后来加回，需要新增保险丝、断路器等条目。
