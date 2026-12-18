# 终局类详细内容清单

**状态**　提案，待维护者确认。关联 #164。本文把本目录五篇设计（终局 01 到 05）里出现的每一种设备、部件、材料和耗材列成清单，并补上设计里隐含但没写出的必需内容，供评审与后续拆分实现任务。名称、档位和数值是占位，细节以对应设计篇为准，不改变它们的规则。

**与本目录各篇的对应**

| 来源篇 | 文档 | 对应清单节 |
| --- | --- | --- |
| 终局 01 | `singularity-reactor.md` 天体解析炉 | 第 1 节，以及第 6、8 节的相关项 |
| 终局 02 | `stellar-forge.md` 恒星熔炉 | 第 2 节，以及第 6、8 节的相关项 |
| 终局 03 | `catalyst-forge.md` 催化熔炉 | 第 3、6 节 |
| 终局 04 | `energy-vault.md` 分层储能塔 | 第 4 节 |
| 终局 05 | `compression-archive.md` 致密压缩 | 第 5、7、9 节 |
| 补全 | 设计里隐含、但落地必需 | 各节中来源写“补全”的行 |

**id 约定**

- 全部形如 `base:xxx`，小写字母加下划线，全局唯一。已登记的 id 原样沿用，不改名。本类没有新增对现有方块 id 的改动。
- 档位后缀沿用 `_t0` 到 `_t9`。对设备、线缆和流体件，后缀是能级，`_t0` 到 `_t7` 对应决策 0004 的八级能级；`_t8`、`_t9` 预留，本类不使用。对环、层这类自带等级的部件，后缀是该部件自己的级别，从 1 起，列“档位”会写明。
- 表中形如 `base:xxx_t3` … `_t7`（5 项）的一行，是一组展开成 5 个 id 的矩阵行，后缀取区间内每个整数。
- 档位栏写 “—” 表示无档位，id 不带后缀。
- 结构件的 id 以结构名作前缀：`resolver_`（解析炉）、`star_forge_`（恒星熔炉）、`catalyst_forge_`（催化熔炉）、`vault_`（储能塔）、`dense_`（压缩）、`particle_`（收集阵列）。装饰块前缀 `deco_`。
- “来源篇”写 “补全” 的条目，设计文档没有直接写出，但结构成形、物流接口或循环闭环必须有。

**已登记 id 的沿用**：线缆 `base:cable_t0` 至 `_t7`、管道 `base:fluid_pipe_t0` 至 `_t7`、储罐 `base:tank`、仓库 `base:warehouse`、箱子 `base:chest`、玻璃 `base:glass`，以及矿石 `base:ore_iron`、`ore_copper`、`ore_tin`、`ore_zinc`、`ore_lead`、`ore_nickel`、`ore_gold`、`ore_quartz`、`ore_sulfur`、`ore_coal`、`basalt`、`specialty_red_crystal`、`specialty_resin_vine` 由其他类持有，本清单只引用，不重复登记。第 7 节致密核的材料名与这些矿石对应。

## 1. 天体解析炉（终局 01）

结构件前缀 `resolver_`。结构等级即控制器与外壳的 `_tN` 后缀，不低于样本等级才能处理该样本。

| id | 名称 | 档位 | 一句话作用 | 来源篇 |
| --- | --- | --- | --- | --- |
| `base:resolver_controller_t3` … `_t7`（5 项） | 解析炉控制器 | t3–t7 | 检查结构并开工，保存余量与批次进度；结构等级不低于样本等级才能处理 | 终局 01 |
| `base:resolver_shell_t3` … `_t7`（5 项） | 解析炉外壳 | t3–t7 | 封闭结构的外壳格，等级须与控制器一致 | 终局 01 |
| `base:resolver_ring_frame` | 环形骨架 | — | 承载三类环的环形底座，决定环位数量 | 补全 |
| `base:resolver_compress_ring_t1` … `_t3`（3 项） | 压缩环 | 部件级 1–3 | 同时处理的样本数为环级 c | 终局 01 |
| `base:resolver_lag_ring_t1` … `_t3`（3 项） | 时滞环 | 部件级 1–3 | 每批时长 600 秒 ÷ (1 + t)；0 级即不安装 | 终局 01 |
| `base:resolver_stab_ring_t1` … `_t3`（3 项） | 稳定环 | 部件级 1–3 | 产出率 70% + 10% × s；0 级即不安装 | 终局 01 |
| `base:resolver_sample_port` | 样本入口 | — | 输入区域样本，按订单预留 | 终局 01 |
| `base:resolver_output_port` | 产物出口 | — | 输出样本产出表中的各项产物，按默认保护检查容量 | 终局 01 |
| `base:resolver_medium_in` | 工质入口 | — | 接入轻质工质气体，每批 20,000 升 | 终局 01 |
| `base:resolver_medium_out` | 高温工质出口 | — | 输出完工返还的 16,000 升高温工质 | 终局 01 |
| `base:resolver_energy_port_t3` … `_t7`（5 项） | 解析炉能量口 | t3–t7 | 接入供电，运行功率每秒 1,000 × (1 + c + t + s) | 终局 01 |
| `base:resolver_status_panel` | 解析炉状态面板 | — | 显示批次进度、产物余量、工质损耗与缺口原因 | 补全 |
| `base:core_drill_t1` … `_t7`（7 项） | 区域取芯钻 | t1–t7 | 人在现场从区域取得区域样本，钻头等级对应可取样本等级 | 终局 01 |
| `base:region_sample_t1` … `_t7`（7 项） | 区域样本 | t1–t7 | 代表一个区域的样本，等级随区域运载等级；具体区域由区域资源表以数据变体声明 | 终局 01 |
| `base:sample_case` | 样本盒 | — | 随身保存多份样本并防止不同区域样本混放 | 补全 |
| `base:hot_medium_cooler` | 高温工质冷却器 | t4 | 把高温工质冷却回轻质工质气体，供循环使用 | 终局 01 |
| `base:hot_medium_generator` | 高温工质发电机 | t5 | 用高温工质发电，降低解析炉的净耗能（归电力类） | 终局 01 |

## 2. 恒星熔炉（终局 02）

结构件前缀 `star_forge_`。核温 5,000 + 2,000 × k 度，k 为 1 到 5 的燃烧档。星痕升级节点的 id 前缀为 `star_forge_up_`，节点效果和点数是占位值，待评审。

| id | 名称 | 档位 | 一句话作用 | 来源篇 |
| --- | --- | --- | --- | --- |
| `base:star_forge_core_controller` | 恒星核心控制器 | t6 | 检查结构、保存燃烧档、余量与星痕进度 | 终局 02 |
| `base:star_forge_core` | 恒星核心 | t6 | 中心方块，持续消耗星核燃料产生核温 | 终局 02 |
| `base:star_forge_core_shell` | 核心约束外壳 | t6 | 包住核心的高温外壳格 | 终局 02 |
| `base:star_forge_ring_t1` … `_t3`（3 项） | 环段 | 环 1–3 | 每环提供 2 个模块位，环数 1 到 3 | 终局 02 |
| `base:star_forge_module_socket` | 模块位底座 | — | 环上的挂接位，装一个舱 | 终局 02 |
| `base:star_forge_smelt_bay` | 熔炼舱 | t6 | 并行 4 × k，处理高温冶炼配方 | 终局 02 |
| `base:star_forge_molten_bay` | 熔融舱 | t6 | 并行 2 × k，直接产出熔融金属，跳过热锭冷却 | 终局 02 |
| `base:star_forge_plasma_bay` | 等离子舱 | t7 | k ≥ 3 才能工作，并行 k，处理等离子配方 | 终局 02 |
| `base:star_forge_fuel_port` | 燃料口 | — | 送入星核燃料，按余量规则连续扣除 | 终局 02 |
| `base:star_forge_item_in` | 物品入口 | — | 舱的固体原料入口 | 补全 |
| `base:star_forge_item_out` | 物品出口 | — | 舱的固体产物出口 | 补全 |
| `base:star_forge_fluid_in` | 流体入口 | — | 舱的流体原料入口（等离子原料等） | 补全 |
| `base:star_forge_molten_out` | 熔融出口 | — | 熔融舱的熔融金属出口 | 终局 02 |
| `base:star_forge_plasma_out` | 等离子出口 | — | 等离子舱的等离子产物出口 | 补全 |
| `base:star_forge_hot_out` | 热锭出口 | — | 高温锭只能送入冷却位，不进普通仓库 | 终局 02 |
| `base:star_forge_energy_port_t6` … `_t7`（2 项） | 熔炉能量口 | t6–t7 | 接入供电 | 补全 |
| `base:star_forge_ignitor` | 点火器 | — | 熄火后再点火，先付 100 份燃料 | 终局 02 |
| `base:star_forge_burn_console` | 燃烧档控制台 | — | 选择燃烧档 k，显示核温、燃料消耗与各舱门槛 | 终局 02 |
| `base:star_forge_upgrade_console` | 星痕升级台 | — | 显示两条里程碑进度，分配星痕点，空闲时免费重置 | 终局 02 |
| `base:star_forge_up_smelt_parallel` | 升级节点：熔炼舱并行 | 点数 3 | +k | 终局 02 |
| `base:star_forge_up_molten_parallel` | 升级节点：熔融舱并行 | 点数 3 | +k | 终局 02 |
| `base:star_forge_up_plasma_parallel` | 升级节点：等离子舱并行 | 点数 4 | +1 | 终局 02 |
| `base:star_forge_up_fuel_saving_1` | 升级节点：燃料节约一 | 点数 2 | 每分钟耗量 −5% | 终局 02 |
| `base:star_forge_up_fuel_saving_2` | 升级节点：燃料节约二 | 点数 3 | 每分钟耗量再 −5% | 终局 02 |
| `base:star_forge_up_heat_boost` | 升级节点：核温增益 | 点数 3 | 核温 +500 度 | 终局 02 |
| `base:star_forge_up_cycle_cut_1` | 升级节点：时长缩减一 | 点数 2 | 批时长 −10% | 终局 02 |
| `base:star_forge_up_cycle_cut_2` | 升级节点：时长缩减二 | 点数 3 | 批时长再 −10% | 终局 02 |
| `base:star_forge_up_ignite_saving` | 升级节点：点火优化 | 点数 1 | 重新点火费用 −50 份 | 终局 02 |
| `base:star_forge_up_mark_boost` | 升级节点：里程碑加速 | 点数 4 | 燃料里程碑阈值降为每 800 份 | 终局 02 |
| `base:star_forge_up_heat_recycle` | 升级节点：余热回收 | 点数 2 | 换档过渡期不额外耗燃料 | 终局 02 |
| `base:star_forge_up_final_license` | 升级节点：终局配方许可 | 点数 5 | 开放最终材料配方 | 终局 02 |

## 3. 催化熔炉与再生设备（终局 03）

结构件前缀 `catalyst_forge_`。催化液的等级写在配方里，对应炉温档位。

| id | 名称 | 档位 | 一句话作用 | 来源篇 |
| --- | --- | --- | --- | --- |
| `base:catalyst_forge_controller` | 催化熔炉控制器 | t7 | 检查结构，开工时锁定常规或汇聚模式 | 终局 03 |
| `base:catalyst_forge_shell` | 催化熔炉外壳 | t6 | 封闭外壳格 | 终局 03 |
| `base:catalyst_forge_coil_t6` … `_t7`（2 项） | 催化加热线圈 | t6–t7 | 满足极高的炉温要求，等级对应催化液档位上限 | 终局 03 |
| `base:catalyst_forge_item_in` | 物品入口 | — | 固体原料入口 | 终局 03 |
| `base:catalyst_forge_item_out` | 物品出口 | — | 产物出口 | 终局 03 |
| `base:catalyst_forge_catalyst_in` | 催化液入口 | — | 从催化液罐取每批用量 | 终局 03 |
| `base:catalyst_forge_residue_out` | 残液出口 | — | 把残液送往再生槽或残液罐，满则不开新批 | 终局 03 |
| `base:catalyst_forge_energy_port_t6` … `_t7`（2 项） | 催化熔炉能量口 | t6–t7 | 接入供电 | 补全 |
| `base:catalyst_forge_preview_panel` | 订单预览面板 | — | 列出每批催化液、返还、净损耗与再生槽负荷 | 终局 03 |
| `base:catalyst_converge_array` | 汇聚阵列 | t7 | 安装后允许汇聚模式：催化液 600、功率与并行 ×2 | 终局 03 |
| `base:catalyst_regenerator` | 再生槽 | t6 | 把残液 1:1 还原为催化液，每秒 100 毫升，另耗少量补料 | 终局 03 |
| `base:catalyst_brewer` | 催化液调配器 | t5 | 用基础原料从催化前体制备新催化液 | 终局 03 |
| `base:catalyst_hand_flask` | 手制催化瓶 | t4 | 首件阶段手工制备少量催化液的容器 | 终局 03 |
| `base:catalyst_tank` | 催化液罐 | t5 | 存放催化液，防止与其他流体混装 | 补全 |
| `base:catalyst_residue_tank` | 残液罐 | t5 | 存放残液，空间不足时熔炉不开新批 | 终局 03 |

## 4. 分层储能塔（终局 04）

结构件前缀 `vault_`。第 n 层容量为 1,000,000,000 × 4^(n−1)，n 取 1 到 8。基础储能柜与阵列单元归电力类。

| id | 名称 | 档位 | 一句话作用 | 来源篇 |
| --- | --- | --- | --- | --- |
| `base:vault_core` | 储能塔核心 | — | 结构的中心，保存存量，结构失效时存量不丢 | 终局 04 |
| `base:vault_layer_t1` … `_t8`（8 项） | 储能层 | 层 1–8 | 第 n 层放 `vault_layer_tn`，每加一层容量 ×4，存量不变 | 终局 04 |
| `base:vault_stabilizer` | 稳定器 | — | 核心四个方向各放一个；缺失时停止输入输出并提示坐标 | 终局 04 |
| `base:vault_port_t3` … `_t7`（5 项） | 储能塔能量口 | t3–t7 | 单独声明输入或输出，有供电等级和每秒速率上限 | 终局 04 |
| `base:vault_shell` | 储能塔外壳 | — | 封闭外壳格 | 补全 |
| `base:vault_panel` | 收支面板 | — | 显示存量、容量、60 秒净流入、充满或耗尽时刻 | 终局 04 |

## 5. 致密压缩与微粒收集设备（终局 05）

前缀 `dense_`、`particle_`。每台压缩机每秒吸收 100 份，收集器每 300 秒产出 1 份星际微粒。

| id | 名称 | 档位 | 一句话作用 | 来源篇 |
| --- | --- | --- | --- | --- |
| `base:dense_compressor` | 致密压缩机 | t5 | 按材料各记进度，轮流吸收，达标产出致密核 | 终局 05 |
| `base:dense_overflow_tap` | 溢出分流口 | — | 接在产线溢出端，把过剩材料引向压缩机 | 终局 05 |
| `base:dense_atlas_terminal` | 致密图鉴终端 | — | 按族显示致密核点亮情况与所需材料 | 终局 05 |
| `base:particle_collector` | 微粒收集器 | t5 | 单台，供电，每 300 秒 1 份星际微粒，断电暂停保留进度 | 终局 05 |
| `base:particle_array_controller` | 收集阵列控制器 | t6 | 检查结构，并行等于收集单元数 | 终局 05 |
| `base:particle_array_shell` | 收集阵列外壳 | t6 | 封闭外壳格 | 终局 05 |
| `base:particle_array_cell` | 收集单元 | t6 | 每个并行 +1，功率同步增加 | 终局 05 |
| `base:particle_array_output` | 收集阵列出口 | — | 输出星际微粒 | 终局 05 |
| `base:particle_array_energy_port` | 收集阵列能量口 | t6 | 接入供电 | 补全 |

## 6. 催化液、燃料与耗材

全部为耗材或流体。流体以毫升记账。

| id | 名称 | 档位 | 一句话作用 | 来源篇 |
| --- | --- | --- | --- | --- |
| `base:catalyst_precursor_t4` … `_t7`（4 项） | 催化前体 | t4–t7 | 调配催化液的基础原料，每档一种 | 终局 03 |
| `base:catalyst_fluid_t4` … `_t7`（4 项） | 催化液 | t4–t7 | 每批消耗，常规 1,000 毫升、汇聚 600 毫升 | 终局 03 |
| `base:catalyst_residue_t4` … `_t7`（4 项） | 催化残液 | t4–t7 | 每批产出常规 900、汇聚 570 毫升，可再生 | 终局 03 |
| `base:catalyst_regen_agent` | 再生补料 | t6 | 再生槽每次还原消耗的少量补料 | 终局 03 |
| `base:star_fuel_feedstock` | 星核燃料原料 | t6 | 合成星核燃料的原料 | 补全 |
| `base:star_core_fuel` | 星核燃料 | t6 | 恒星核心每分钟耗 10 × k² 份 | 终局 02 |
| `base:resolver_medium_gas` | 轻质工质气体 | t5 | 解析炉每批 20,000 升 | 终局 01 |
| `base:resolver_medium_hot` | 高温工质 | t5 | 每批返还 16,000 升，可发电或冷却 | 终局 01 |
| `base:stellar_particle` | 星际微粒 | t7 | 微粒收集器的产出，终局材料的原料 | 终局 05 |

## 7. 压缩介质：致密核与图鉴

id 规则 `dense_core_<材料名>`，一种材料一颗；族共 6 个，每族至少 1 颗才能合成原初合金。目标数量是占位值，新材料按同规则追加。致密核不进普通库存分类，按图鉴显示。

| id | 名称 | 档位 | 一句话作用 | 来源篇 |
| --- | --- | --- | --- | --- |
| `base:dense_core_iron` | 铁致密核 | — | 族：基础金属；目标 10,000 份 | 终局 05 |
| `base:dense_core_copper` | 铜致密核 | — | 族：基础金属；目标 10,000 份 | 终局 05 |
| `base:dense_core_tin` | 锡致密核 | — | 族：基础金属；目标 10,000 份 | 终局 05 |
| `base:dense_core_zinc` | 锌致密核 | — | 族：基础金属；目标 10,000 份 | 终局 05 |
| `base:dense_core_lead` | 铅致密核 | — | 族：基础金属；目标 10,000 份 | 终局 05 |
| `base:dense_core_nickel` | 镍致密核 | — | 族：基础金属；目标 10,000 份 | 终局 05 |
| `base:dense_core_gold` | 金致密核 | — | 族：稀有金属；目标 2,000 份 | 终局 05 |
| `base:dense_core_quartz` | 石英致密核 | — | 族：晶体；目标 5,000 份 | 终局 05 |
| `base:dense_core_red_crystal` | 红晶致密核 | — | 族：晶体；目标 5,000 份 | 终局 05 |
| `base:dense_core_basalt` | 玄武岩粉致密核 | — | 族：矿物；目标 5,000 份 | 终局 05 |
| `base:dense_core_sulfur` | 硫致密核 | — | 族：矿物；目标 5,000 份 | 终局 05 |
| `base:dense_core_resin` | 树脂致密核 | — | 族：聚合物；目标 5,000 份 | 终局 05 |
| `base:dense_core_coal` | 煤致密核 | — | 族：能源物质；目标 10,000 份 | 终局 05 |

## 8. 终局材料与组件

三种合金按形态规则展开：`<材料>_<dust|tiny_dust|ingot|plate|rod|wire|gear|tube|molten>`，对应粉、碎粉、锭、板、杆、线、齿轮、管、熔融，微份见工业核心篇材料表。其余材料只列已被配方用到的形态。

| id | 名称 | 档位 | 一句话作用 | 来源篇 |
| --- | --- | --- | --- | --- |
| `base:stellar_alloy_dust` | 星熔合金粉 | t7 | 星熔合金的粉形态 | 终局 02 |
| `base:stellar_alloy_tiny_dust` | 星熔合金碎粉 | t7 | 星熔合金的碎粉形态 | 终局 02 |
| `base:stellar_alloy_ingot` | 星熔合金锭 | t7 | 星熔合金的锭形态；加工档 7，锭为热锭，恒星熔炉产出 | 终局 02 |
| `base:stellar_alloy_plate` | 星熔合金板 | t7 | 星熔合金的板形态 | 终局 02 |
| `base:stellar_alloy_rod` | 星熔合金杆 | t7 | 星熔合金的杆形态 | 终局 02 |
| `base:stellar_alloy_wire` | 星熔合金线 | t7 | 星熔合金的线形态 | 终局 02 |
| `base:stellar_alloy_gear` | 星熔合金齿轮 | t7 | 星熔合金的齿轮形态 | 终局 02 |
| `base:stellar_alloy_tube` | 星熔合金管 | t7 | 星熔合金的管形态 | 终局 02 |
| `base:stellar_alloy_molten` | 星熔合金熔融 | t7 | 星熔合金的熔融形态 | 终局 02 |
| `base:catalyst_alloy_dust` | 催化合金粉 | t6 | 催化合金的粉形态 | 终局 03 |
| `base:catalyst_alloy_tiny_dust` | 催化合金碎粉 | t6 | 催化合金的碎粉形态 | 终局 03 |
| `base:catalyst_alloy_ingot` | 催化合金锭 | t6 | 催化合金的锭形态；加工档 6，催化熔炉主产物，用于炉衬与再生槽 | 终局 03 |
| `base:catalyst_alloy_plate` | 催化合金板 | t6 | 催化合金的板形态 | 终局 03 |
| `base:catalyst_alloy_rod` | 催化合金杆 | t6 | 催化合金的杆形态 | 终局 03 |
| `base:catalyst_alloy_wire` | 催化合金线 | t6 | 催化合金的线形态 | 终局 03 |
| `base:catalyst_alloy_gear` | 催化合金齿轮 | t6 | 催化合金的齿轮形态 | 终局 03 |
| `base:catalyst_alloy_tube` | 催化合金管 | t6 | 催化合金的管形态 | 终局 03 |
| `base:catalyst_alloy_molten` | 催化合金熔融 | t6 | 催化合金的熔融形态 | 终局 03 |
| `base:primal_alloy_dust` | 原初合金粉 | t7 | 原初合金的粉形态 | 终局 05 |
| `base:primal_alloy_tiny_dust` | 原初合金碎粉 | t7 | 原初合金的碎粉形态 | 终局 05 |
| `base:primal_alloy_ingot` | 原初合金锭 | t7 | 原初合金的锭形态；加工档 7，集齐致密核加一份超高温材料合成 | 终局 05 |
| `base:primal_alloy_plate` | 原初合金板 | t7 | 原初合金的板形态 | 终局 05 |
| `base:primal_alloy_rod` | 原初合金杆 | t7 | 原初合金的杆形态 | 终局 05 |
| `base:primal_alloy_wire` | 原初合金线 | t7 | 原初合金的线形态 | 终局 05 |
| `base:primal_alloy_gear` | 原初合金齿轮 | t7 | 原初合金的齿轮形态 | 终局 05 |
| `base:primal_alloy_tube` | 原初合金管 | t7 | 原初合金的管形态 | 终局 05 |
| `base:primal_alloy_molten` | 原初合金熔融 | t7 | 原初合金的熔融形态 | 终局 05 |
| `base:star_ceramic_dust` | 耐星陶瓷粉 | t6 | 矿物，外壳与炉衬的原料 | 终局 02 |
| `base:star_ceramic_ingot` | 耐星陶瓷锭 | t6 | 烧结成耐极高温的外壳件 | 终局 02 |
| `base:dense_lattice_ingot` | 致密晶块 | t7 | 晶体，压缩环与储能层的骨架 | 终局 05 |
| `base:dense_lattice_plate` | 致密切片 | t7 | 晶体切片，储能层与外壳衬板 | 终局 04 |
| `base:void_glass_plate` | 真空玻璃板 | t6 | 观察窗与高温外壳的透明件 | 补全 |
| `base:plasma_stream` | 等离子流 | t7 | 等离子舱的流体产物 | 终局 02 |
| `base:plasma_condensate` | 等离子凝液 | t7 | 等离子流冷凝后的可运输流体 | 终局 02 |
| `base:primal_ring_core` | 原初环芯 | t7 | 解析炉三级环与恒星熔炉第三环的最后一级部件 | 终局 05 |
| `base:primal_stabilizer_core` | 原初稳定芯 | t7 | 储能塔第 8 层与稳定器的最后一级部件 | 终局 05 |
| `base:primal_converge_core` | 原初汇聚芯 | t7 | 汇聚阵列的最后一级部件 | 终局 05 |
| `base:primal_cell_core` | 原初单元芯 | t7 | 收集阵列第 n 个以后单元的最后一级部件 | 终局 05 |

## 9. 终局物品、蓝图与奖励

蓝图是大型结构的投影图纸，不凭空发放结构件。

| id | 名称 | 档位 | 一句话作用 | 来源篇 |
| --- | --- | --- | --- | --- |
| `base:blueprint_resolver` | 解析炉蓝图 | — | 研究后得到，投影结构并列缺料清单 | 终局 01 |
| `base:blueprint_star_forge` | 恒星熔炉蓝图 | — | 同上 | 终局 02 |
| `base:blueprint_catalyst_forge` | 催化熔炉蓝图 | — | 同上 | 终局 03 |
| `base:blueprint_vault` | 储能塔蓝图 | — | 同上 | 终局 04 |
| `base:blueprint_particle_array` | 收集阵列蓝图 | — | 同上 | 终局 05 |
| `base:dense_atlas_stamp_base_metal` | 基础金属族印章 | — | 基础金属族集齐时获得的纪念物 | 补全 |
| `base:dense_atlas_stamp_rare_metal` | 稀有金属族印章 | — | 同上 | 补全 |
| `base:dense_atlas_stamp_crystal` | 晶体族印章 | — | 同上 | 补全 |
| `base:dense_atlas_stamp_mineral` | 矿物族印章 | — | 同上 | 补全 |
| `base:dense_atlas_stamp_polymer` | 聚合物族印章 | — | 同上 | 补全 |
| `base:dense_atlas_stamp_energy` | 能源物质族印章 | — | 同上 | 补全 |
| `base:primal_medal` | 终局勋章 | — | 首次完成原初合金订单时获得，进度句号 | 终局 05 |

## 10. 装饰方块

前缀 `deco_`。装饰块不参与结构成形，也不能替代外壳。

| id | 名称 | 档位 | 一句话作用 | 来源篇 |
| --- | --- | --- | --- | --- |
| `base:deco_star_ceramic_block` | 耐星陶瓷块 | — | 结构外观与建筑 | 补全 |
| `base:deco_star_ceramic_pillar` | 耐星陶瓷柱 | — | 承重外观柱 | 补全 |
| `base:deco_star_ceramic_brick` | 耐星陶瓷砖 | — | 墙面 | 补全 |
| `base:deco_void_glass_block` | 真空玻璃块 | — | 透明建筑块 | 补全 |
| `base:deco_resolver_walkway` | 解析炉走道 | — | 环形结构的检修走道 | 补全 |
| `base:deco_star_lamp` | 星光灯 | — | 高亮度光源 | 补全 |
| `base:deco_vault_plinth` | 储能塔基座 | — | 塔身装饰基座 | 补全 |
| `base:deco_vault_pillar` | 储能塔装饰柱 | — | 塔身装饰柱 | 补全 |
| `base:deco_catalyst_pipe_frame` | 催化管架 | — | 暴露管线的外观框架 | 补全 |
| `base:deco_catalyst_glow_conduit` | 催化发光管 | — | 装饰导管，发光 | 补全 |
| `base:deco_primal_alloy_block` | 原初合金块 | — | 九锭压成的储物与建筑块 | 补全 |
| `base:deco_primal_alloy_grate` | 原初合金格栅 | — | 通风与走道 | 补全 |
| `base:deco_stellar_alloy_block` | 星熔合金块 | — | 九锭压成的储物与建筑块 | 补全 |
| `base:deco_catalyst_alloy_block` | 催化合金块 | — | 九锭压成的储物与建筑块 | 补全 |
| `base:deco_dense_core_pedestal` | 致密核展台 | — | 摆放一颗致密核 | 补全 |
| `base:deco_dense_atlas_wall` | 图鉴展墙 | — | 按族陈列致密核与印章 | 补全 |

## 数量汇总

| 节 | 条目数 |
| --- | ---: |
| 1. 天体解析炉（终局 01） | 47 |
| 2. 恒星熔炉（终局 02） | 34 |
| 3. 催化熔炉与再生设备（终局 03） | 17 |
| 4. 分层储能塔（终局 04） | 17 |
| 5. 致密压缩与微粒收集设备（终局 05） | 9 |
| 6. 催化液、燃料与耗材 | 18 |
| 7. 压缩介质：致密核与图鉴 | 13 |
| 8. 终局材料与组件 | 38 |
| 9. 终局物品、蓝图与奖励 | 12 |
| 10. 装饰方块 | 16 |
| 合计 | 221 |

## 待补与其他类的交界

- **组件**：终局设备配方要用的高档机壳、控制板、驱动件、执行件、流体件（t6、t7）归工业核心篇的组件表，本类只引用。
- **线缆与管道**：高能级线缆与流体管道沿用已登记的 `base:cable_t0` 至 `_t7` 与 `base:fluid_pipe_t0` 至 `_t7`，不另立。
- **基础储能**：储能柜、储能阵列及其单元归电力类；第 4 节只含分层储能塔。
- **发电与冷却**：高温工质发电机列在第 1 节仅为接口占位，具体发电数值归电力类；热锭冷却位归工业核心篇结构篇。
- **区域样本变体**：每个区域的 `region_sample` 变体、样本产出表中的具体产物（轻金属粉、硅砂、稀有痕量等）由世界篇区域资源表声明，待其合入后补入第 8 节。
- **致密核扩充**：第 7 节只列 13 种，新材料按 `dense_core_<材料名>` 追加；每族目标数量需要平衡评审。
- **星际微粒的用途**：设计只说明它是终局原料，具体配方未定，待补；目前只作为第 6 节占位。
- **终局装备**：原初合金制成的工具、武器与护甲归工具类，待终局方向确认后补充。
- **升级节点**：第 2 节 12 个星痕节点的效果和点数是占位，需要与维护者确认后固定。
- **装饰块**：第 10 节只含终局专用风格，通用建筑块归装饰类。
