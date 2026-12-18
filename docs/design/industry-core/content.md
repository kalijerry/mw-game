# 工业核心：详细内容清单

**状态**　提案，待维护者确认。关联任务 #158。本篇是 [材料](materials.md)、[矿床](ore.md)、[结构](structures.md)、[控制板](circuits.md)、[化工](chemistry.md)、[多模式结构](parallel-structures.md)、[培养罐与放射源](culture-and-radiation.md)、[束能窗口](energy-window.md)、[研究](research.md)、[分格储罐](storage-arrays.md)、[流水装配线](assembly-line.md) 各篇以及[决策 0004](../../decisions/0004-progression.md) 的内容汇总：把各篇出现的每种设备、材料、组件和耗材列成表，并补上各篇隐含但未写明的必需条目（每档变体、各形态材料、耗材来源）。它不是 1:1 的外部内容复刻，只列 mw-game 自己需要的东西。全部名称、数值均为自有设计。

## 约定

**来源篇列。** 写文件名（去掉 `.md`）表示该篇明确写到；写「补·文件名」表示该篇的机制需要它，但原文没有单列；`0004` 表示来自决策 0004。

**ID 约定。**

- 一律 `base:` 前缀加小写下划线，全局唯一。
- 已登记的 id 原样沿用，标注「已登记」：`workbench`、`furnace`、`chest`、`generator`、`press`、`crusher`、`assembler`、`warehouse`、`tank`、`battery`，线缆 `cable` 与 `cable_t0`…`cable_t7`，物料管 `pipe` 与 `pipe_t0`…`pipe_t7`，流体管 `fluid_pipe` 与 `fluid_pipe_t0`…`fluid_pipe_t7`，`wire`，十种矿石 `ore_*`，矿根 `ore_root_0`…`ore_root_4`，水 `water`，`specialty_*` 三种特产方块。
- 档位后缀沿用 `_t0`…`_t9`：已登记的无后缀机器 id 就是该族的 t1，t2 起加 `_t2`…；新增的设备、结构、组件一律显式带后缀，包括 t1；只有一档的条目不带后缀。t8、t9 保留给后续扩展，本篇不用。
- 材料物品用「形态前缀 + 材料名」：`base:ingot_iron`、`base:plate_copper`。形态前缀与已登记的方块 id（如 `plate`、`wire`、`pipe`）不会冲突，因为材料名总是跟在后面。管形态的前缀用 `tube`，避免与物料管混淆。
- 表中以 `<材料>`、`<矿石>` 等尖括号表示按列表展开的 id，每条的展开数写在档位列的 `×N`。

**档位含义。**

| 档位 | 含义 |
| --- | --- |
| t0 | 手工与无电，首件阶段 |
| t1 至 t3 | 基础、中期，对应稳定生产 |
| t4 至 t7 | 高阶与终局，对应规模供应 |

档位等于供电等级，与 0004 的八级能级一致（t0 至 t7）。材料另有「加工档」0 至 7，只决定熔炼和热加工所需的最低能级，写在材料表里，不用后缀。

---

## 1 机器（单格）

单格设备用于首件和小批量，规模化后由第 2 节的大型结构接手。同一族各档的功能相同，高档靠机壳、控制板和驱动件（见第 9 节）提升工位与超频，规则见 materials。

| id | 名称 | 档位 | 一句话作用 | 来源篇 |
| --- | --- | --- | --- | --- |
| base:workbench | 工作台 | t0 | 手工加工与合成，首件路线的起点。已登记 | 0004 |
| base:furnace | 熔炉 | t1–t3 | 直接熔炼矿石为锭，产出炉渣。t1 已登记，t2 起为 `furnace_t2`、`furnace_t3` | ore |
| base:press | 压板机 | t1–t5 | 锭压成板，无损。t1 已登记 | materials |
| base:crusher | 粉碎机 | t1–t5 | 任一形态粉碎成粉与碎粉，也做矿石破碎。t1 已登记 | materials |
| base:lathe_t1 | 车床 | t1–t5 | 1 锭车成 2 杆，无损 | materials |
| base:wire_drawer_t1 | 拉丝机 | t1–t5 | 1 杆拉成 1 线，无损 | materials |
| base:former_t1 | 成型机 | t1–t5 | 3 锭成 1 齿轮，2 锭成 1 管 | materials |
| base:washer_t1 | 洗选机 | t1–t4 | 破碎后的矿石洗选，分出碎粉和尾砂 | ore |
| base:separator_t3 | 尾砂分离机 | t3–t6 | 从尾砂中补收主产物、伴生与痕量成分 | ore |
| base:assembler | 装配机 | t1–t7 | 用机壳、控制板、功能件和线缆装配设备与组件。t1 已登记 | materials |
| base:still_t1 | 小型蒸馏釜 | t1 | 一次只取一种馏分，其余存为塔底残油，化工首件 | chemistry |
| base:drill_t1 | 矿根钻机 | t1–t3 | 放在矿根上按固定序列持续出矿，一级每 10 秒、二级每 5 秒、三级每 2.5 秒 1 块 | ore |
| base:cooling_rack | 冷却架 | t0 | 无需供电，每块热锭冷却 60 秒，首件路线 | structures |
| base:cooler_t2 | 冷却器 | t2–t4 | 每块热锭 5 秒、耗 30 毫升冷却液，产出温水 | structures |
| base:generator | 发电机 | t1 | 基础发电。已登记，其余发电设备见发电类 | 0004 |
| base:battery | 电池 | t1 | 小型储能。已登记，储能阵列见发电类 | 0004 |

## 2 多方块结构与部件

结构按蓝图成形，规则见 structures：事件触发检查、缺格列表、失效保留进度。一座结构由控制器、外壳、端口和专用部件组成。

### 2.1 结构控制器

控制器的档位表示该结构可达的供电等级范围。

| id | 名称 | 档位 | 一句话作用 | 来源篇 |
| --- | --- | --- | --- | --- |
| base:smelter_controller_t1 | 冶炼炉控制器 | t1–t4 | 管炉温、炉衬、工位（3 至 7 节炉膛），负责高温冶炼 | structures |
| base:forming_controller_t2 | 成型族控制器 | t2–t6 | 一座结构换模覆盖压板、车削、拉丝、成型四种工艺 | parallel-structures |
| base:ore_complex_controller_t2 | 选矿族控制器 | t2–t6 | 换模覆盖破碎、洗选、尾砂分离 | parallel-structures |
| base:chem_controller_t2 | 化工族控制器 | t2–t6 | 换模覆盖反应与两档裂解，管催化床 | chemistry |
| base:tower_controller_t2 | 分馏塔控制器 | t2–t5 | 按塔层数收集前 k 种馏分，余量成塔底残油 | chemistry |
| base:assembly_line_controller_t3 | 装配线控制器 | t3–t7 | 分段流水，缺料只卡一段 | assembly-line |
| base:cleanroom_controller_t3 | 洁净车间控制器 | t3–t6 | 管洁净度升降与开工良率锁定 | circuits |
| base:server_room_controller_t2 | 机房控制器 | t2–t5 | 产出算力，冷却不足只停产不损坏 | research |
| base:culture_controller_t2 | 培养罐控制器 | t2–t4 | 管接种、菌群翻倍、断供减半与批产量 | culture-and-radiation |
| base:compartment_tank_controller_t1 | 分格储罐控制器 | t1–t4 | 每格一种流体，预留时绑定格子 | storage-arrays |
| base:beam_controller_t4 | 束能腔控制器 | t4–t7 | 管束能窗口与加速器，窗口内才推进 | energy-window |

### 2.2 外壳与端口

| id | 名称 | 档位 | 一句话作用 | 来源篇 |
| --- | --- | --- | --- | --- |
| base:shell_t1 | 结构外壳 | t1–t7 | 蓝图的外壳格，档位限制结构可达的供电等级 | structures |
| base:port_item_in | 物料入口 | — | 结构的物料输入端口 | structures |
| base:port_item_out | 物料出口 | — | 结构的物料输出端口，默认保护输出 | structures |
| base:port_fluid_in_t1 | 流体入口 | t1–t7 | 流体输入端口，每秒吞吐随流体件档位 | structures |
| base:port_fluid_out_t1 | 流体出口 | t1–t7 | 流体输出端口，每个馏分一个出口 | structures |
| base:port_energy_t1 | 能量口 | t1–t7 | 每个口按输入面检查供电等级与过压 | structures |
| base:port_supply | 耗材口 | — | 接收耐火砖、催化剂等耗材，缺料写进订单原因 | structures |
| base:port_exhaust | 排放口 | — | 输出烟尘等副产物，满了就不开新批 | structures |

### 2.3 结构专用部件

| id | 名称 | 档位 | 一句话作用 | 来源篇 |
| --- | --- | --- | --- | --- |
| base:smelter_chamber | 炉膛节 | — | 冶炼炉可伸缩段，3 节 1 工位，每多 2 节加 1 工位，7 节 3 工位 | structures |
| base:tower_layer | 塔层 | — | 分馏塔每层多分出一种馏分，至多 5 层 | chemistry |
| base:catalyst_bed | 催化床 | — | 化工结构内的床层，每 50 批从耗材口扣 1 份催化剂 | chemistry |
| base:cleanroom_panel | 洁净壁板 | — | 洁净车间的密封围壁 | circuits |
| base:cleanroom_door | 洁净门 | — | 开门瞬间洁净度降到 70 | circuits |
| base:compute_rack | 算力机柜 | — | 机房的算力来源，一座一级机房每秒 100 算力 | research |
| base:line_segment | 装配段 | — | 流水线的一段，自带本段输入口，同一时刻只容纳一批 | assembly-line |
| base:tank_cell_t1 | 储罐格 | t1–t4 | 分格储罐的一格，一级 100,000 毫升，只存一种流体 | storage-arrays |
| base:source_chamber | 放射源仓 | — | 放入多根源棒，按各自半衰期整段减半，累计辐射强度 | culture-and-radiation |

## 3 线缆、管线与信号线

线缆和管道的档位只是约束，更换线缆不会自动升高供电等级，见 0004 第 2 节。

| id | 名称 | 档位 | 一句话作用 | 来源篇 |
| --- | --- | --- | --- | --- |
| base:cable | 线缆（通用） | — | 无档位的基础线缆。已登记 | 0004 |
| base:cable_t0 | 线缆 | t0–t7 | 每档一种，额定等级与输送上限随档位。已登记，展开为 `cable_t0` 至 `cable_t7` | 0004 |
| base:pipe | 物料管（通用） | — | 无档位的基础物料管。已登记 | 0004 |
| base:pipe_t0 | 物料管 | t0–t7 | 运送固体物料，每档吞吐不同。已登记 | 0004 |
| base:fluid_pipe | 流体管（通用） | — | 无档位的基础流体管。已登记 | 0004 |
| base:fluid_pipe_t0 | 流体管 | t0–t7 | 运送流体，每档吞吐与耐温不同。已登记 | chemistry |
| base:wire | 信号线 | — | 细导线，传递开关与状态信号，不输能。已登记 | 0004 |

## 4 终端与控制

| id | 名称 | 档位 | 一句话作用 | 来源篇 |
| --- | --- | --- | --- | --- |
| base:order_terminal_t1 | 订单终端 | t1 | 下单、预览首批与整单交期、峰值功率和能耗，显示卡点原因 | 0004 |
| base:research_bench_t3 | 研究台 | t3 | 放样品扫描，消耗算力，完成后按存档永久解锁配方 | research |
| base:blueprint_blank | 空白蓝图 | — | 记录一种结构的外壳格、端口与伸缩段 | structures |
| base:blueprint_<结构> | 结构蓝图 | —（×11） | 每种结构一张，对应第 2.1 节的 11 种控制器，可在世界中投影预览 | structures |

## 5 升级与插件

升级件可在设备空闲时换装；有在制批次时挂起，最后一批完工后再换，规则见 materials。

| id | 名称 | 档位 | 一句话作用 | 来源篇 |
| --- | --- | --- | --- | --- |
| base:liner_t1 | 炉衬 | t1–t3 | 决定冶炼炉最高温度 2,000、3,000、4,500 度，每层支撑 20 批 | structures |
| base:filter_t1 | 过滤器 | t1–t3 | 决定洁净度上限 95、99、100 | circuits |
| base:accelerator_t1 | 加速器 | t1–t3 | 束能每秒净增 50 起，耗能每秒 30 起，高档增速更快 | energy-window |
| base:regulator | 内置调节器 | — | 束能不高于下阈值时开、不低于上阈值时关，阈值可在窗口内设定 | energy-window |

## 6 存储与介质

大宗仓储、物流网络和单液库归[物流类](../logistics/README.md)，这里只列工业线直接用到的。

| id | 名称 | 档位 | 一句话作用 | 来源篇 |
| --- | --- | --- | --- | --- |
| base:chest | 箱子 | t1 | 基础物料暂存。已登记 | 0004 |
| base:warehouse | 基地仓库 | t1 | 基地级公共库存，缺料补齐时从这里取。已登记 | structures |
| base:tank | 储罐 | t1 | 单液储存。已登记，每档容量见物流类 | chemistry |
| base:bucket | 桶 | t0 | 手持流体容器，只用于首件和应急，量产走管道 | chemistry |

分格储罐的储罐格见第 2.3 节，源棒与放射源仓见第 2.3 节和第 11 节。

## 7 资源与矿物

矿床由矿体和矿根组成，矿体用普通矿石块，矿根是不可开采的特殊块。各区域矿床表见世界类 `../world/region-ore-tables.md`。

| id | 名称 | 档位 | 一句话作用 | 来源篇 |
| --- | --- | --- | --- | --- |
| base:ore_coal | 煤矿石 | — | 燃料与碳粉来源。已登记 | ore |
| base:ore_copper | 铜矿石 | — | 导体材料主矿。已登记 | ore |
| base:ore_gold | 金矿石 | — | 高导电材料。已登记 | ore |
| base:ore_iron | 铁矿石 | — | 主线基础金属。已登记 | ore |
| base:ore_lead | 铅矿石 | — | 低温软金属。已登记 | ore |
| base:ore_nickel | 镍矿石 | — | 合金与中阶金属。已登记 | ore |
| base:ore_quartz | 石英矿石 | — | 晶体类材料来源。已登记 | ore |
| base:ore_sulfur | 硫矿石 | — | 化工原料。已登记 | chemistry |
| base:ore_tin | 锡矿石 | — | 青铜与低温金属。已登记 | ore |
| base:ore_zinc | 锌矿石 | — | 黄铜与镀层。已登记 | ore |
| base:ore_silver | 银矿石 | — | 高导电材料，材料表已有银，缺矿石块，新增 | 补·ore |
| base:ore_bauxite | 铝土矿石 | — | 铝的主矿，新增 | 补·ore |
| base:ore_chromium | 铬矿石 | — | 不锈钢与高档炉衬原料，新增 | 补·ore |
| base:ore_titanium | 钛矿石 | — | 高阶结构金属，新增 | 补·ore |
| base:ore_tungsten | 钨矿石 | — | 最高加工档金属，新增 | 补·ore |
| base:ore_uranium | 铀矿石 | — | 源棒原料，新增 | 补·culture-and-radiation |
| base:ore_root_0 | 矿根 | 0–4（×5） | 矿床中心的不可开采块，放钻机后永续产出。已登记，展开为 `ore_root_0` 至 `ore_root_4`，对应五个深度带或矿床类别 | ore |
| base:outcrop_<矿石> | 露头 | —（×16） | 矿床正上方的少量地表方块，外观提示主矿，每种矿石一种 | ore |
| base:specialty_frost_moss | 霜苔 | — | 特产材料。已登记，可作菌种样本的稀有来源 | culture-and-radiation |
| base:specialty_red_crystal | 红晶 | — | 特产材料。已登记 | 补·research |
| base:specialty_resin_vine | 树脂藤 | — | 特产材料。已登记，聚合物树脂的来源 | 补·materials |

## 8 材料与形态

### 8.1 形态

形态由材料属性推导，规则见 materials：金属全套九种，晶体五种，矿物两种（可熔的另有锭），聚合物五种。请求不存在的形态时加载器报告原因。含量单位为微份，1 份 = 120 微份。

| id | 名称 | 档位 | 一句话作用 | 来源篇 |
| --- | --- | --- | --- | --- |
| base:powder_<材料> | 粉 | 随加工档 | 1 份，粉碎与合成的基本形态 | materials |
| base:fines_<材料> | 碎粉 | 随加工档 | 1/4 份，手工损耗与选矿副产的返还形态，4 份可直接合成 1 份粉 | materials |
| base:ingot_<材料> | 锭 | 随加工档 | 1 份，熔炼的基本产物（晶体称晶块） | materials |
| base:plate_<材料> | 板 | 随加工档 | 1 份，压板机产物（晶体称切片） | materials |
| base:rod_<材料> | 杆 | 随加工档 | 1/2 份，车床产物 | materials |
| base:wire_<材料> | 线 | 随加工档 | 1/2 份，拉丝机产物，导体用 | materials |
| base:gear_<材料> | 齿轮 | 随加工档 | 3 份，成型机产物 | materials |
| base:tube_<材料> | 管 | 随加工档 | 2 份，成型机产物 | materials |
| base:molten_<材料> | 熔融（流体） | 随加工档 | 1 份 = 120 毫升，熔炼与铸造的中间态 | materials |

晶体的锭与板用 `base:boule_<材料>`（晶块）和 `base:slice_<材料>`（切片）代替 `ingot_`、`plate_`，其余形态同名。

### 8.2 材料表

材料表只写四项属性，形态由类别推导。下表每行一种材料，「可用形态」按类别展开。

| id（材料名） | 名称 | 档位 | 一句话作用 | 来源篇 |
| --- | --- | --- | --- | --- |
| copper | 铜 | 加工档 0，硬度 2，导电 | 金属，线缆与控制板导体 | materials |
| tin | 锡 | 加工档 0，硬度 1，导电 | 金属，低温软金属，合金原料 | materials |
| lead | 铅 | 加工档 0，硬度 1，不导电 | 金属，屏蔽与低温合金 | materials |
| zinc | 锌 | 加工档 1，硬度 3，不导电 | 金属，黄铜原料 | materials |
| bronze | 青铜 | 加工档 1，硬度 4，不导电 | 合金，早期结构件 | materials |
| iron | 铁 | 加工档 1，硬度 5，不导电 | 金属，主线基础结构件 | materials |
| gold | 金 | 加工档 1，硬度 2，导电 | 金属，高可靠导体 | materials |
| silver | 银 | 加工档 1，硬度 2，导电 | 金属，高导电 | materials |
| brass | 黄铜 | 加工档 1，硬度 3，导电 | 合金，线缆接头与端口 | 补·materials |
| nickel | 镍 | 加工档 2，硬度 4，不导电 | 金属，中阶合金原料 | materials |
| steel | 钢 | 加工档 2，硬度 6，不导电 | 合金，中阶机壳 | materials |
| aluminum | 铝 | 加工档 2，硬度 3，导电 | 金属，轻型机壳与线缆 | 补·ore |
| stainless | 不锈钢 | 加工档 3，硬度 7，不导电 | 合金，化工容器与管道 | 补·chemistry |
| chromium | 铬 | 加工档 3，硬度 8，不导电 | 金属，炉衬与不锈钢 | 补·structures |
| uranium | 铀 | 加工档 3，硬度 5，不导电 | 金属，源棒原料 | 补·culture-and-radiation |
| titanium | 钛 | 加工档 4，硬度 7，不导电 | 金属，高阶机壳与结构 | 补·ore |
| tungsten | 钨 | 加工档 5，硬度 9，不导电 | 金属，最高温炉衬与终局件 | 补·structures |
| quartz | 石英 | 加工档 1，硬度 7，不导电 | 晶体，五种形态 | ore |
| silicon | 硅 | 加工档 3，硬度 6，导电 | 晶体，晶片与芯片原料，破片以碎晶返还 | circuits |
| coal | 煤 | 加工档 0，硬度 2，不导电 | 矿物，粉与碎粉，烟尘可再处理成碳粉 | structures |
| sulfur | 硫 | 加工档 0，硬度 1，不导电 | 矿物，粉与碎粉，化工原料 | 补·chemistry |
| stone | 石 | 加工档 0，硬度 4，不导电 | 矿物，粉与碎粉，破碎副产石粉 | 0004 |
| plastic | 塑料 | 加工档 2，硬度 2，不导电 | 聚合物，绝缘与外壳 | chemistry |
| rubber | 橡胶 | 加工档 1，硬度 1，不导电 | 聚合物，线缆绝缘与密封 | 补·chemistry |
| resin | 树脂 | 加工档 0，硬度 1，不导电 | 聚合物，从树脂藤得到，塑料与橡胶的早期来源 | 补·materials |

展开数核对：金属 17 种 × 9 形态 = 153；晶体 2 种 × 5 形态 = 10；矿物 3 种 × 2 形态 = 6；聚合物 3 种 × 5 形态 = 15；合计 184。

### 8.3 副产与中间物

| id | 名称 | 档位 | 一句话作用 | 来源篇 |
| --- | --- | --- | --- | --- |
| base:slag | 炉渣 | — | 直接熔炼的声明损耗，不可回收，订单里单列 | ore |
| base:tailings | 尾砂 | — | 破碎洗选未回收的部分，可先存后补收 | ore |
| base:soot | 烟尘 | — | 冶炼与燃烧的副产物，送排放口，可再处理成碳粉 | structures |
| base:powder_carbon | 碳粉 | — | 烟尘再处理得到，也可由煤直接粉碎 | 补·structures |
| base:fines_silicon | 碎晶 | — | 芯片少出的部分返还，粉碎后重新拉晶 | circuits |

## 9 组件与电路

设备由机壳、控制板、功能件和线缆装配。每类组件各管一项能力，见 materials。

| id | 名称 | 档位 | 一句话作用 | 来源篇 |
| --- | --- | --- | --- | --- |
| base:casing_t1 | 机壳 | t1–t7 | 决定设备能级，即供电等级上限 | materials |
| base:control_board_t1 | 控制板 | t1–t7 | 决定并行工位，每高出设备能级一级加 1 个工位，最多加 2 个 | materials |
| base:drive_t1 | 驱动件 | t1–t7 | 旋转动力，比设备高至少一级时解锁超频档 | materials |
| base:actuator_t1 | 执行件 | t1–t7 | 推压与抓取，决定压板、成型等执行类工艺的能级 | materials |
| base:fluid_part_t1 | 流体件 | t1–t7 | 泵送，决定流体口每秒吞吐 | materials |
| base:wafer_g2 | 晶片 | g2–g5（×4） | 在洁净车间里切出的芯片坯料，按工艺代命名 | circuits |
| base:chip_g2 | 芯片 | g2–g5（×4） | 每批 8 片，实际片数由开工时洁净度锁定（99 以上 8，95 至 98 为 7，90 至 94 为 6） | circuits |
| base:discrete_part | 分立元件 | — | 第 1 代控制板的配方原料 | circuits |

工艺代说明：第 g 代可制造能级 g、g+1、g+2 的控制板，同一能级的各代控制板是同一种物品。第 1 代不需要芯片，所以芯片与晶片只有 g2 至 g5。组件按 id 展开：机壳、控制板、驱动件、执行件、流体件各 7 档共 35 个，晶片与芯片各 4 个，分立元件 1 个，合计 44 个。

## 10 工具

本表只列工业主线必需的手工路线工具。采集、战斗与通用工具归[工具类](../tools/README.md)。

| id | 名称 | 档位 | 一句话作用 | 来源篇 |
| --- | --- | --- | --- | --- |
| base:hammer | 手锤 | t0 | 手工锤板（3 锭成 2 板），损耗以碎粉返还 | materials |
| base:file | 锉刀 | t0 | 手工锉杆（1 锭成 1 杆）与手工齿轮，损耗以碎粉返还 | materials |
| base:prospector_t1 | 探测器 | t1–t3 | 一级 48 格显示位置与主矿，二级 96 格加成分，三级 160 格加剩余块数与矿根，结果写入游戏内地图 | ore |

## 11 消耗品与催化剂

| id | 名称 | 档位 | 一句话作用 | 来源篇 |
| --- | --- | --- | --- | --- |
| base:refractory_brick | 耐火砖 | — | 炉衬每 20 批消耗 1 块，缺砖时不开新批 | structures |
| base:catalyst | 催化剂 | — | 化工催化床每 50 批消耗 1 份 | chemistry |
| base:culture_sample | 菌种样本 | — | 培养罐接种用，从特产稀有材料中获得，首件 | culture-and-radiation |
| base:source_rod_t1 | 源棒 | t1–t3 | 放进放射源仓，各档初始强度和半衰期不同，到期整段减半 | culture-and-radiation |
| base:source_rod_depleted | 衰竭源棒 | — | 强度减到 0 的源棒，可回收铀碎粉，保证守恒 | 补·culture-and-radiation |

## 12 流体

| id | 名称 | 档位 | 一句话作用 | 来源篇 |
| --- | --- | --- | --- | --- |
| base:water | 水 | — | 洗选、冷却与蒸汽原料。已登记 | 0004 |
| base:crude_oil | 原油 | — | 分馏塔原料，每批 1,000 毫升 | chemistry |
| base:light_gas | 轻气 | — | 第 1 层馏分 100，可明确允许焚烧并单列损耗 | chemistry |
| base:naphtha | 石脑油 | — | 第 2 层馏分 300 | chemistry |
| base:light_oil | 轻油 | — | 第 3 层馏分 250，也是裂解的目标产物 | chemistry |
| base:heavy_oil | 重油 | — | 第 4 层馏分 250，裂解原料 | chemistry |
| base:bitumen | 沥青 | — | 第 5 层馏分 100 | chemistry |
| base:residue_oil_k1 | 塔底残油 | k1–k4（×4） | 按塔层数 k 存放，保留尚未分出的组成，只可由更高的塔继续分离 | chemistry |
| base:hydrogen | 氢 | — | 裂解耗材，轻度 20、重度 40 毫升 | chemistry |
| base:coolant | 冷却液 | — | 冷却器每块热锭耗 30 毫升，机房每秒耗 10 毫升 | structures |
| base:warm_water | 温水 | — | 冷却液加热后的回流，可循环 | structures |
| base:nutrient | 营养液 | — | 培养罐菌群翻倍所需 | culture-and-radiation |
| base:solvent | 溶剂 | — | 聚合与洗选的辅助流体，化工终端产物 | 补·chemistry |
| base:acid | 酸液 | — | 金属精炼与芯片蚀刻 | 补·circuits |
| base:fuel_oil | 燃料油 | — | 重油改质得到的燃料，供发电类设备 | 补·chemistry |

熔融态流体按材料展开，见第 8.1 节的 `base:molten_<材料>`，共 20 个。

## 13 装饰与功能方块

| id | 名称 | 档位 | 一句话作用 | 来源篇 |
| --- | --- | --- | --- | --- |
| base:shell_window | 观察窗 | — | 结构外壳位置可替换的透明格，不影响成形判断 | 补·structures |
| base:hazard_plate | 警示板 | — | 标记高温或放射区域的地板与墙面 | 补·structures |
| base:floor_grate | 格栅地板 | — | 车间地面，可走人，不影响洁净度 | 补·circuits |
| base:pipe_rack | 管线架 | — | 成排固定管道与线缆的支架 | 补·structures |

---

## 数量汇总

「行数」为表中的行数，「展开 id 数」为按档位、材料、形态展开后的 id 数量，括号内为已登记的数量。

| 节 | 表行数 | 展开 id 数 |
| --- | ---: | ---: |
| 1 机器（单格） | 16 | 54 |
| 2 多方块结构与部件 | 28 | 91 |
| 3 线缆、管线与信号线 | 7 | 28 |
| 4 终端与控制 | 4 | 14 |
| 5 升级与插件 | 4 | 10 |
| 6 存储与介质 | 4 | 4 |
| 7 资源与矿物 | 21 | 40 |
| 8 材料与形态 | 39（形态 9、材料 25、副产 5） | 189（形态物品 184、副产 5） |
| 9 组件与电路 | 8 | 44 |
| 10 工具 | 3 | 5 |
| 11 消耗品与催化剂 | 5 | 7 |
| 12 流体 | 15 | 18 |
| 13 装饰与功能方块 | 4 | 4 |
| 合计 | 158 | 508 |

说明：第 8 节的熔融态流体 20 种已计入形态物品，第 12 节不重复计。已登记的 id 共 57 个（含无后缀线缆、物料管、流体管与全部 `_t0` 至 `_t7`），约占一成，其余为新增提案。第 3 节三类管线各 8 档加 4 个无档位 id 共 28 个。

## 待补与其他类的交界

- **发电与储能。** `generator`、`battery` 只作登记沿用，各档发电、储能阵列、输电见 `../power/README.md`，不在本篇重复。
- **物流与存储。** 箱子、仓库、单液库、物料管与流体管的吞吐规则见 `../logistics/README.md`。本篇只列工业线直接用到的储罐格和桶。
- **矿床与区域。** 各区域的矿床类型表、深度带与高阶矿可达性见 `../world/region-ore-tables.md`。新增的六种矿石（银、铝土、铬、钛、钨、铀）需要在那里登记分布，并为它们补矿根类别。
- **培养罐。** 配方、温度与物料去向见 `../bio/culture-vat.md`，本篇只列设备、菌群与源棒。
- **催化熔炉与终局材料。** 极高温结构、催化液与终局材料见 `../endgame/README.md`，本篇的炉衬只到 3 级。
- **工具与战斗。** 采集工具、模块化工具、防具与武器归 `../tools/README.md`，本篇不涉及武器与防具。
- **未写配方。** 本篇只列条目，各条目的配方（输入、输出、时长、能耗）仍由各篇的验收样例和后续任务补全，包括塑料、橡胶、溶剂、酸液、燃料油的化工路线，铝土到铝、铬到不锈钢的冶炼路线，耐火砖的原料（需要一种黏土类原料，待与世界类对齐），以及第 5 节占位的超频件是否保留。
- **图形资源。** 新增 id 的贴图与图标由美术类统一，现有 `cable_t*`、`pipe_t*` 与 `fluid_pipe_t*` 共用外观，各档单独外观待美术类安排。
