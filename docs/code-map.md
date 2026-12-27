# 代码地图

由 `python3 -B tools/code_map.py` 生成，不要手改。说明取自各包入口文件顶部的 `//!`，改那里再重新生成。
负责人是提交历史里占三分之二以上的作者，占不到的留空。领域划分写在各包清单的 `[package.metadata.code-map]`，老包在 `tools/code_map_rules.py`。
模块之间怎么配合见[模块总览](overview/README.md)。

## 入口与宿主

| 包 | 做什么 | 入口 | 负责人 |
| --- | --- | --- | --- |
| `mw-actions` | 编排层：把一个玩家操作拆给若干领域，核对后一次性应用 | [src/lib.rs](../crates/mw-actions/src/lib.rs) | kalijerry |
| `mw-agent` | 无窗口代理宿主：不开窗口与图形设备，按固定步长推进 `mw-play` 一局游戏，通过 JSON 命令协议（标准输入输出脚本回放或遥测探针扩展）供自动化与 AI 代理驱动 | [src/lib.rs](../client/agent/src/lib.rs) | kalijerry |
| `mw-android` | 安卓入口：把安装包里的资源解到应用自己的目录，再启动客户端 | [src/lib.rs](../client/android/src/lib.rs) | kalijerry |
| `mw-autoplay` | 自动玩家：不开窗口，像真人一样用键鼠输入和背包点选把一局生存从空手往后推，记下每一步花的游戏时间、点击次数、等待和卡住的原因 | [src/lib.rs](../client/autoplay/src/lib.rs) | kalijerry |
| `mw-desktop` | 客户端程序本体：窗口、标题界面和游戏局 | [src/lib.rs](../client/desktop/src/lib.rs) | kalijerry |
| `mw-factory-host` | 工厂线宿主胶水：把工业（机器、电网）、管线、储罐、多方块结构与热力站点收归同一份运行态 | [src/lib.rs](../crates/mw-factory-host/src/lib.rs) | kalijerry |
| `mw-headless` | 无窗口运行器与基准共用的电路接线与宿主分页执行器 | [src/lib.rs](../apps/mw-headless/src/lib.rs) | kalijerry |
| `mw-local-host` | 本地宿主：在本进程里开一个权威服务，供本机玩家的客户端连接，单人世界用 | [src/lib.rs](../client/host/src/lib.rs) | kalijerry |
| `mw-pack-host` | 两种宿主共享的存档记录键与世界配置分组，不启动任何玩法系统 | [src/lib.rs](../apps/mw-pack-host/src/lib.rs) | kalijerry |
| `mw-packs` | 玩法包的宿主无关接线：内容声明（方块、物品、配方、生物种类）与按装配计划汇总的注册表 | [src/lib.rs](../crates/mw-packs/src/lib.rs) | kalijerry |
| `mw-play` | 体素世界里的一局游戏：世界生成、区块流式加载、玩家和方块编辑串成每帧一次的调用 | [src/lib.rs](../client/play/src/lib.rs) | kalijerry |
| `mw-runtime` | 世界运行时 | [src/lib.rs](../crates/mw-runtime/src/lib.rs) | kalijerry |
| `mw-simulator` | 命令行订单回放：按游戏时间跑工业参考模型并核对结果 | [src/main.rs](../apps/mw-simulator/src/main.rs) | kalijerry |

## 联机

| 包 | 做什么 | 入口 | 负责人 |
| --- | --- | --- | --- |
| `mw-accounts` | 认证实现：独立服务端用的账号密码（`FileAccounts`）和局域网开放用的只认用户名（`Offline`），都只存在开服机器上，不依赖任何中心服务 | [src/lib.rs](../crates/mw-accounts/src/lib.rs) | kalijerry |
| `mw-claims` | 领地权限与回家传送 | [src/lib.rs](../crates/mw-claims/src/lib.rs) | kalijerry |
| `mw-gates` | 区域通行与领域隔离的纯规则 | [src/lib.rs](../crates/mw-gates/src/lib.rs) | kalijerry |
| `mw-journal` | 单个权威实例的只追加交接日志（重做日志） | [src/lib.rs](../crates/mw-journal/src/lib.rs) | kalijerry |
| `mw-mod-claims` | 领地、队伍和个人回家点 | [src/lib.rs](../crates/mw-mod-claims/src/lib.rs) | kalijerry |
| `mw-mod-gates` | 区域通行、货运门和封印区 | [src/lib.rs](../crates/mw-mod-gates/src/lib.rs) | kalijerry |
| `mw-net` | 客户端联机会话门面：在独立后台线程运行异步网络协议，对外暴露非阻塞轮询接口 | [src/lib.rs](../client/net/src/lib.rs) | kalijerry |
| `mw-net-glue` | 游戏层（`mw-play`）和会话层（`mw-net`）之间的换算 | [src/lib.rs](../client/glue/src/lib.rs) | kalijerry |
| `mw-network` | 加密联机：探测、公共区块和玩家场景同步 | [src/lib.rs](../network/src/lib.rs) | kalijerry |
| `mw-optrace` | 联机操作追踪：一次操作从按键到画面生效的每一步时刻 | [src/lib.rs](../crates/mw-optrace/src/lib.rs) |  |
| `mw-player-db` | 把联机玩家分片存进本地嵌入式数据库，每世界一库（#1238） | [src/lib.rs](../crates/mw-player-db/src/lib.rs) | kalijerry |
| `mw-player-store` | 联机权威端的单维玩家检查点 | [src/lib.rs](../crates/mw-player-store/src/lib.rs) | kalijerry |
| `mw-portmap` | 请家用路由器把一个端口转给本机（UPnP IGD 或 NAT-PMP），关服时撤掉 | [src/lib.rs](../crates/mw-portmap/src/lib.rs) | kalijerry |
| `mw-relay` | 联机中继的协议和状态 | [src/lib.rs](../crates/mw-relay/src/lib.rs) |  |
| `mw-relayd` | 中继程序的套接字与线程部分；协议和状态在 `mw-relay` | [src/lib.rs](../apps/mw-relayd/src/lib.rs) |  |
| `mw-session` | 联机会话的内存协议规则 | [src/lib.rs](../crates/mw-session/src/lib.rs) | kalijerry |
| `mw-transport` | 载具（小船、矿车与坐骑）的运动规则与宿主共用的约定：只做几何与积分，不读写物品、实体台账、联机或渲染 | [src/lib.rs](../crates/mw-transport/src/lib.rs) | kalijerry |
| `mw-wire` | 联机消息格式与版本追踪 | [src/lib.rs](../crates/mw-wire/src/lib.rs) | kalijerry |

## 世界与生成

| 包 | 做什么 | 入口 | 负责人 |
| --- | --- | --- | --- |
| `mw-chronicle` | 基地变更年表 | [src/lib.rs](../crates/mw-chronicle/src/lib.rs) | kalijerry |
| `mw-coord` | 世界格子坐标的统一类型、水平上限和读写格式 | [src/lib.rs](../crates/mw-coord/src/lib.rs) | kalijerry |
| `mw-expedition` | 废城探险的规则库与第一张固定地图（#1879 第一块与 Wave 3 规则扩展） | [src/lib.rs](../crates/mw-expedition/src/lib.rs) | kalijerry |
| `mw-fluidfield` | 地下流体田：每块田的种类、初始储量和基础产率，产率随储量衰减，停抽后缓慢恢复 | [src/lib.rs](../crates/mw-fluidfield/src/lib.rs) | kalijerry |
| `mw-hamlet` | 自然生成的小村：三间小屋围着一口井，立在一小块整平的草地上 | [src/lib.rs](../crates/mw-hamlet/src/lib.rs) |  |
| `mw-mainline` | 底座四幕主线纯规则库：常量、4×5 裂隙门校验、圣所定位与门座、界核守卫首领战及通关账本 | [src/lib.rs](../crates/mw-mainline/src/lib.rs) | kalijerry |
| `mw-map` | 俯视地图：按列记住地表、渲染成小地图与全屏地图的像素，并提供聊天坐标解析和只读叠加标记投影 | [src/lib.rs](../crates/mw-map/src/lib.rs) | kalijerry |
| `mw-map-world` | 把体素世界换成地图列数据 | [src/lib.rs](../crates/mw-map-world/src/lib.rs) | kalijerry |
| `mw-maptile` | 网页地图用的列数据瓦片 | [src/lib.rs](../crates/mw-maptile/src/lib.rs) | kalijerry |
| `mw-mod-blocks` | 方块状态与形状接线：把 `mw_items` 里门、活板、栅栏门、布帘等规则模块接到方块表 | [src/lib.rs](../crates/mw-mod-blocks/src/lib.rs) | kalijerry |
| `mw-mod-chronicle` | 基地年表与只读外部通道 | [src/lib.rs](../crates/mw-mod-chronicle/src/lib.rs) | kalijerry |
| `mw-mod-environment` | 环境域：时间与天气的唯一写者，状态域 `base:environment` v1 | [src/lib.rs](../crates/mw-mod-environment/src/lib.rs) | kalijerry |
| `mw-mod-expedition` | 废城探险的接线模块：安全站登记台、泵站控制台、维修间物资柜三种站点 | [src/lib.rs](../crates/mw-mod-expedition/src/lib.rs) |  |
| `mw-mod-fluidfield` | 地下流体田与抽取设备 | [src/lib.rs](../crates/mw-mod-fluidfield/src/lib.rs) | kalijerry |
| `mw-mod-survey` | 勘探图层接线 | [src/lib.rs](../crates/mw-mod-survey/src/lib.rs) | kalijerry |
| `mw-mod-terrain` | 地形域：唯一写格子的规则 | [src/lib.rs](../crates/mw-mod-terrain/src/lib.rs) | kalijerry |
| `mw-mod-worldext` | 世界扩展 | [src/lib.rs](../crates/mw-mod-worldext/src/lib.rs) | kalijerry |
| `mw-oredist` | 区域资源表、空间分布与采掘产量 | [src/lib.rs](../crates/mw-oredist/src/lib.rs) | kalijerry |
| `mw-ruins` | 遗迹与浮礁 | [src/lib.rs](../crates/mw-ruins/src/lib.rs) | kalijerry |
| `mw-sites` | 区块顺序无关的两阶段世界结构生成核心包 | [src/lib.rs](../crates/mw-sites/src/lib.rs) |  |
| `mw-survey` | 玩家勘测图层、知识等级、探测器扫描、勘测卷与只读查询 | [src/lib.rs](../crates/mw-survey/src/lib.rs) | kalijerry |
| `mw-village` | 村庄经济的规则：村民的行当与岗位、货单、每日限量与价格 | [src/lib.rs](../crates/mw-village/src/lib.rs) | kalijerry |
| `mw-world` | 体素世界核心：方块注册、区块存储、加载规划、变更事件和网格数据 | [src/lib.rs](../crates/mw-world/src/lib.rs) | kalijerry |
| `mw-worldgen` | 种子确定性的地形与世界生成 | [src/lib.rs](../crates/mw-worldgen/src/lib.rs) | kalijerry |
| `mw-zone` | 分区排队与借用：网络忙不过来时排队变慢，不拒绝接入 | [src/lib.rs](../crates/mw-zone/src/lib.rs) | kalijerry |

## 存档

| 包 | 做什么 | 入口 | 负责人 |
| --- | --- | --- | --- |
| `mw-migrate` | 存档升级 | [src/lib.rs](../crates/mw-migrate/src/lib.rs) | kalijerry |
| `mw-mod-settle` | 离线追帧结算接线模块 | [src/lib.rs](../crates/mw-mod-settle/src/lib.rs) | kalijerry |
| `mw-save` | 世界存档：只保存玩家改过的区块和世界元数据，其余区块由种子重新生成 | [src/lib.rs](../crates/mw-save/src/lib.rs) | kalijerry |
| `mw-settle` | 离线追帧结算：按预算分批追游戏时间 | [src/lib.rs](../crates/mw-settle/src/lib.rs) | kalijerry |

## 画面

| 包 | 做什么 | 入口 | 负责人 |
| --- | --- | --- | --- |
| `mw-blastfx` | 炸药爆炸的画面：显卡上推演一小片热气流，把火、烟、尘画成和世界同向的小方块 | [src/lib.rs](../client/blastfx/src/lib.rs) | kalijerry |
| `mw-graphics` | 渲染器：独占显卡资源，只读借用一份完整场景来画 | [src/lib.rs](../client/graphics/src/lib.rs) | kalijerry |
| `mw-horizon` | 超远视距：把加载范围之外的地形存成高度场，在显卡上逐像素追踪 | [src/lib.rs](../client/horizon/src/lib.rs) | kalijerry |
| `mw-lab` | 实验功能的清单、开关状态和出错退回 | [src/lib.rs](../crates/mw-lab/src/lib.rs) | kalijerry |
| `mw-lab-neural` | 实验版的修正网络：通用超分（FSR 3）先放大一遍，再由自己训练的小 U 形网络决定每个像素信历史、信本帧样本还是信通用结果 | [src/lib.rs](../client/lab/neural/src/lib.rs) | kalijerry |
| `mw-lab-occlusion` | 实验：显卡两遍遮挡剔除 | [src/lib.rs](../client/lab/occlusion/src/lib.rs) | kalijerry |
| `mw-lab-reconstruction` | 只用项目画面制作时域重建的训练、验证和验收数据 | [src/lib.rs](../client/lab/reconstruction/src/lib.rs) | kalijerry |
| `mw-landmark` | 巨型建筑的远景：区块没载入的地方，照整座的方块清单画一份简化的，走多远都是完整的一座 | [src/lib.rs](../client/landmark/src/lib.rs) | kalijerry |
| `mw-metal` | 原生 macOS Metal 渲染后端（`mw-metal`） | [src/lib.rs](../client/metal/src/lib.rs) | HOTXIANG |
| `mw-radiance` | 最高档的光追全局光照：阳光、天光和灯光照到方块上，再弹到别的方块上 | [src/lib.rs](../client/radiance/src/lib.rs) | kalijerry |
| `mw-scene` | 场景数据与网格格式，不引用窗口和图形库 | [src/lib.rs](../client/src/lib.rs) | kalijerry |
| `mw-space-mesh` | 把大环上的方块做成弯过的网格，给渲染器当作一个会动的格子来画 | [src/lib.rs](../client/space-mesh/src/lib.rs) | kalijerry |
| `mw-stream` | 区块流式加载 | [src/lib.rs](../client/stream/src/lib.rs) | kalijerry |

## 界面与输入

| 包 | 做什么 | 入口 | 负责人 |
| --- | --- | --- | --- |
| `mw-audio` | 音效框架：游戏事件 → 音效提示（`Cue`）→ 混音规则 → 播放指令（`Play`）→ 后端 | [src/lib.rs](../client/audio/src/lib.rs) | kalijerry |
| `mw-audio-out` | 声卡后端：把 `mw-audio` 的播放指令交给 rodio 出声 | [src/lib.rs](../client/audio-out/src/lib.rs) | kalijerry |
| `mw-camera` | 监控探头的画面：视野范围、领地裁剪、画面编码与差量 | [src/lib.rs](../crates/mw-camera/src/lib.rs) | kalijerry |
| `mw-chat` | 聊天框与斜杠命令：消息记录、输入行编辑、命令解析和补全 | [src/lib.rs](../client/chat/src/lib.rs) | kalijerry |
| `mw-cheats` | 创造和调试指令的语法、取值范围与规则，单机与服务端共用 | [src/lib.rs](../crates/mw-cheats/src/lib.rs) | kalijerry |
| `mw-hudlayout` | 界面层叠与遮挡框架：给屏幕上所有界面元素定统一的层级，并在摆放时避开彼此 | [src/lib.rs](../client/hudlayout/src/lib.rs) | kalijerry |
| `mw-inspector` | 引擎调试器窗口：看时间线录制、找卡顿原因、对比两份录制、看两次运行从哪一刻起不一样 | [src/main.rs](../client/inspector/src/main.rs) |  |
| `mw-keymap` | 按键动作登记表与冲突规则 | [src/lib.rs](../crates/mw-keymap/src/lib.rs) | kalijerry |
| `mw-mod-camera` | 监控探头与监控屏：各是一格一个站点的接线模块，规则与设置文本都在这里，单机与服务端共用 | [src/lib.rs](../crates/mw-mod-camera/src/lib.rs) | kalijerry |
| `mw-ui` | 与渲染器无关的游戏界面 | [src/lib.rs](../crates/mw-ui/src/lib.rs) | kalijerry |
| `mw-uipaint` | 把渲染器无关的界面接到 egui：绘制命令画成 egui 图形，egui 输入事件翻译成界面事件 | [src/lib.rs](../client/uipaint/src/lib.rs) | kalijerry |

## 玩家、生物与战斗

| 包 | 做什么 | 入口 | 负责人 |
| --- | --- | --- | --- |
| `mw-armor` | 载具各向异性方向装甲纯规则库 | [src/lib.rs](../crates/mw-armor/src/lib.rs) | HOTXIANG |
| `mw-behavior` | 生物自己会做的事：闲逛、停下张望、绕开墙和悬崖走、受惊逃跑、跟着饲料走、脚下空了往下掉、掉进水里浮着游回岸 | [src/lib.rs](../crates/mw-behavior/src/lib.rs) | kalijerry |
| `mw-combat` | 整数战斗规则 | [src/lib.rs](../crates/mw-combat/src/lib.rs) | kalijerry |
| `mw-diet` | 饮食与本地厨房的确定性规则 | [src/lib.rs](../crates/mw-diet/src/lib.rs) | kalijerry |
| `mw-enchant` | 铭刻附魔纯规则库：词条目录、词条共鸣、环境共鸣阵扫描、确定性三路线预览、融合/拓印/祛魔计划校验、`ench.v1` 二进制编解码与只读外部加值钩子 | [src/lib.rs](../crates/mw-enchant/src/lib.rs) | HOTXIANG |
| `mw-fauna` | 野生动物表与出没规则：有哪些野生动物、体型步速、打倒掉什么、住在哪些生态、哪一列区块刷一群 | [src/lib.rs](../crates/mw-fauna/src/lib.rs) | kalijerry |
| `mw-gear` | 组装工具的无图形核心：材料、部件、性能公式、损坏与修复、浇铸记账 | [src/lib.rs](../crates/mw-gear/src/lib.rs) | kalijerry |
| `mw-individual` | 带基因组的个体物品：种子、幼体、样本载体共用的附加数据约定 | [src/lib.rs](../crates/mw-individual/src/lib.rs) | kalijerry |
| `mw-mod-actors` | 基础生物域接线模块：编号、名称映射、位姿、停放桶、移动余数与推进时刻 | [src/lib.rs](../crates/mw-mod-actors/src/lib.rs) | kalijerry |
| `mw-mod-combat` | 敌对生物、精英、守卫塔的整秒结算 | [src/lib.rs](../crates/mw-mod-combat/src/lib.rs) | kalijerry |
| `mw-mod-diet` | 饮食、营养均衡、菜品多样性与本地厨房协同接线模块 | [src/lib.rs](../crates/mw-mod-diet/src/lib.rs) | kalijerry |
| `mw-mod-gear` | 组装工具、背包扩容过滤与夜间暗度/泛光灯接线模块 | [src/lib.rs](../crates/mw-mod-gear/src/lib.rs) | kalijerry |
| `mw-mod-player` | 玩家域接线模块（背包段）：两套背包、模式、选中格、权威位姿与个人重生点 | [src/lib.rs](../crates/mw-mod-player/src/lib.rs) | kalijerry |
| `mw-mod-vitals` | 体征域：每个玩家的生命、氧气、死亡序号与自然回复计时 | [src/lib.rs](../crates/mw-mod-vitals/src/lib.rs) | kalijerry |
| `mw-mod-waypoints` | 路标接线：每个玩家一本路标簿，规则取自 `mw_items::tools_map_waypoints`，单机与服务端共用 | [src/lib.rs](../crates/mw-mod-waypoints/src/lib.rs) | kalijerry |
| `mw-omni` | 万象仪的能力规则：带在身上能飞、不掉饱食、不摔伤，空中失去后缓降到地面；插入核心解锁复制样本和随身打开库网（见 `Record`） | [src/lib.rs](../crates/mw-omni/src/lib.rs) | kalijerry |
| `mw-player` | 第一人称玩家手感：固定步长移动、体素碰撞、射线、挖掘、放置和快捷栏 | [src/lib.rs](../crates/mw-player/src/lib.rs) | kalijerry |
| `mw-vitals` | 玩家生命值、氧气和伤害规则：整数点数、整数毫秒，不依赖任何包 | [src/lib.rs](../crates/mw-vitals/src/lib.rs) | kalijerry |
| `mw-voyage` | 远行：生存里去外域采矿并运回家的规则 | [src/lib.rs](../crates/mw-voyage/src/lib.rs) | kalijerry |
| `mw-weapon-training` | 独立训练局按游戏时刻处理观察点名、炮手确认、逐口放行和翻牌记账 | [src/lib.rs](../crates/mw-weapon-training/src/lib.rs) | kalijerry |
| `mw-wear` | 工具与装备的耐久磨损 | [src/lib.rs](../crates/mw-wear/src/lib.rs) | kalijerry |

## 物品、建造与内容

| 包 | 做什么 | 入口 | 负责人 |
| --- | --- | --- | --- |
| `mw-board` | 团队需求板 | [src/lib.rs](../crates/mw-board/src/lib.rs) | kalijerry |
| `mw-casting` | 砂床浇铸的规则：在砂床上挖槽，把一锅铜锡水引到各个铸模里 | [src/lib.rs](../crates/mw-casting/src/lib.rs) | kalijerry |
| `mw-construct` | 大蓝图的分帧建造队列：计划逐格放置，分批扣料，可暂停、续建和存盘 | [src/lib.rs](../crates/mw-construct/src/lib.rs) | kalijerry |
| `mw-content` | 基础内容数据：哪些方块是电缆、机器、发电和储能设备，以及它们的数值 | [src/lib.rs](../crates/mw-content/src/lib.rs) | kalijerry |
| `mw-drops` | 世界里的掉落物：从方块、机器、死亡或玩家手里落到地上的物品堆 | [src/lib.rs](../crates/mw-drops/src/lib.rs) |  |
| `mw-economy` | 观察式引导与奖励账本 | [src/lib.rs](../crates/mw-economy/src/lib.rs) | kalijerry |
| `mw-enclosure` | 封闭空间成形检测：玩家自由围合，没有固定蓝图 | [src/lib.rs](../crates/mw-enclosure/src/lib.rs) | kalijerry |
| `mw-items` | 物品、背包与合成的数据模型 | [src/lib.rs](../crates/mw-items/src/lib.rs) | kalijerry |
| `mw-life-support` | 外域前哨的生保账：氧、二氧化碳、水、热，全部整数，只按游戏秒推进 | [src/lib.rs](../crates/mw-life-support/src/lib.rs) | kalijerry |
| `mw-mod-containers` | 箱子与遗物箱领域：槽位、转移、清空与 `chests` v4 存档编码 | [src/lib.rs](../crates/mw-mod-containers/src/lib.rs) | kalijerry |
| `mw-mod-drops` | 世界掉落物物理、合并与拾取接线模块 | [src/lib.rs](../crates/mw-mod-drops/src/lib.rs) |  |
| `mw-mod-economy` | 工分兑换、奖励袋发放、奖杯里程碑与任务引导接线模块 | [src/lib.rs](../crates/mw-mod-economy/src/lib.rs) | kalijerry |
| `mw-mod-research` | 研究解锁图与能级成长接线模块 | [src/lib.rs](../crates/mw-mod-research/src/lib.rs) | kalijerry |
| `mw-mod-structure` | 多方块结构识别与内容分片认领接线模块 | [src/lib.rs](../crates/mw-mod-structure/src/lib.rs) | kalijerry |
| `mw-payload` | 方块实体与物品之间搬运内容的接口：箱子拆下来带着里面的东西，放下去再还原 | [src/lib.rs](../crates/mw-payload/src/lib.rs) | kalijerry |
| `mw-quest` | 任务书规则：章节文件格式、默认与自定义的叠加合并，以及团队进度账本 | [src/lib.rs](../crates/mw-quest/src/lib.rs) | kalijerry |
| `mw-research` | 研究解锁：首次物品可达性和整数产出条件 | [src/lib.rs](../crates/mw-research/src/lib.rs) | kalijerry |
| `mw-sandbox` | 基础沙盒的内容 | [src/lib.rs](../crates/mw-sandbox/src/lib.rs) | kalijerry |
| `mw-sculpt` | 无头体素雕刻规则库：选区、几何、模式、遮罩、剪贴板、历史撤销与笔刷会话 | [src/lib.rs](../crates/mw-sculpt/src/lib.rs) |  |
| `mw-showcase` | 样板场景搭建器：在超平坦预设上搭**正在运转**的样板厂房、核电站厂区和大型造型，以及光影验收景观 | [src/lib.rs](../client/showcase/src/lib.rs) | kalijerry |
| `mw-structure` | 多方块结构：按蓝图认出搭好的结构 | [src/lib.rs](../crates/mw-structure/src/lib.rs) | kalijerry |
| `mw-trials` | 功能试玩场景：每个场景是一份现搭的超平坦存档，加上进场时要给玩家的状态 | [src/lib.rs](../client/trials/src/lib.rs) | kalijerry |
| `mw-wiki` | 物品与配方百科的数据导出 | [src/lib.rs](../apps/mw-wiki/src/lib.rs) | kalijerry |

## 工业与机器

| 包 | 做什么 | 入口 | 负责人 |
| --- | --- | --- | --- |
| `mw-antimatter` | 反物质的规则：打靶慢慢攒、磁阱要不断电、转运瓶有时限 | [src/lib.rs](../crates/mw-antimatter/src/lib.rs) | kalijerry |
| `mw-beam` | 束流：一条束线由直线注入段和可选的储存环组成，算出到终端还剩多少束、能量多高，以及哪种终端用得上 | [src/lib.rs](../crates/mw-beam/src/lib.rs) | kalijerry |
| `mw-bioprocess` | 神经机架的布局规则：数据链路、供养回路，以及一组机架合起来给库网多少算力和订单调度路数 | [src/lib.rs](../crates/mw-bioprocess/src/lib.rs) | kalijerry |
| `mw-cold` | 冷量网络的纯规则：冷站出冷，管线按长度和管径漏冷、限流，用户按分到的比例自动降负荷 | [src/lib.rs](../crates/mw-cold/src/lib.rs) | kalijerry |
| `mw-contract` | 工程合同的规则：区域办事处的一张订单，要几座厂的成品按规格、按批次凑齐 | [src/lib.rs](../crates/mw-contract/src/lib.rs) | kalijerry |
| `mw-core` | 工业链条两端共用的数据类型 | [src/lib.rs](../crates/mw-core/src/lib.rs) | kalijerry |
| `mw-decay` | 超重核素热线的纯规则：打靶出料、边走边衰变、快速分离、冷冻锁存、稳定化 | [src/lib.rs](../crates/mw-decay/src/lib.rs) |  |
| `mw-endgame` | 终局巨构的无图形规则核心：天体解析炉等终局设备的批次、进度、余量与缺口原因 | [src/lib.rs](../crates/mw-endgame/src/lib.rs) | kalijerry |
| `mw-endgame-grid` | 终局设备与电网的接线：把 `mw-endgame` 的规则核心接成 `mw_power::PowerClient`，储能塔接成电网里的一个储能 | [src/lib.rs](../crates/mw-endgame-grid/src/lib.rs) | kalijerry |
| `mw-extraction` | 多级逆流萃取：料液里的几种元素按“级数、相比、酸度”分进有机相和水相 | [src/lib.rs](../crates/mw-extraction/src/lib.rs) | kalijerry |
| `mw-heavyhaul` | 大件运输的规则：超限件有尺寸和重量，走哪条路、用什么车、怎么吊、拆不拆，都在这里算 | [src/lib.rs](../crates/mw-heavyhaul/src/lib.rs) | kalijerry |
| `mw-high-bay` | 立体仓库：货架格、入库台、出库台，一台堆垛机在巷道里一趟一趟地存取 | [src/lib.rs](../crates/mw-high-bay/src/lib.rs) | kalijerry |
| `mw-industry` | 单压机、单装配机的确定性工业参考模型 | [src/lib.rs](../crates/mw-industry/src/lib.rs) | kalijerry |
| `mw-instrument` | 仪表和自动调节的规则：测点读数、三旋钮调节器、联锁 | [src/lib.rs](../crates/mw-instrument/src/lib.rs) | kalijerry |
| `mw-launch` | 发射场的规则：火箭由转运车送上发射台，加注、倒计时、升空，返回舱和助推级按时回来 | [src/lib.rs](../crates/mw-launch/src/lib.rs) | kalijerry |
| `mw-machine` | 加工机器：配方、批次、进度，以及按电网排产的工厂驱动 | [src/lib.rs](../crates/mw-machine/src/lib.rs) | kalijerry |
| `mw-machine-ui` | 机器界面与机器库之间的适配 | [src/lib.rs](../crates/mw-machine-ui/src/lib.rs) | kalijerry |
| `mw-millrace` | 水渠送水：给一张水渠格子表，算每架轮子分到多少水、落多深 | [src/lib.rs](../crates/mw-millrace/src/lib.rs) | kalijerry |
| `mw-mod-antimatter` | 世界里的打靶点和磁阱 | [src/lib.rs](../crates/mw-mod-antimatter/src/lib.rs) | kalijerry |
| `mw-mod-beam` | 世界里的束线：认出离子源、管道、磁铁和终端，沿着方块追一遍，告诉宿主哪些终端收得到束 | [src/lib.rs](../crates/mw-mod-beam/src/lib.rs) | kalijerry |
| `mw-mod-bioprocess` | 神经机架的算力出口：认出世界里的汇聚交换机柜和神经机架，按布局规则给库网算力 | [src/lib.rs](../crates/mw-mod-bioprocess/src/lib.rs) | kalijerry |
| `mw-mod-cold` | 冷量网络接进工厂：认出冷管、冷站和用冷的机器，按 `mw_cold` 分冷量，让分不够的机器放慢 | [src/lib.rs](../crates/mw-mod-cold/src/lib.rs) | kalijerry |
| `mw-mod-contract` | 工程合同的接线模块：在世界里认出合同台、检测台和工地台 | [src/lib.rs](../crates/mw-mod-contract/src/lib.rs) | kalijerry |
| `mw-mod-cold` | 冷量网络接进工厂：认出冷管、冷站和用冷的机器，按 `mw_cold` 分冷量，让分不够的机器放慢 | [src/lib.rs](../crates/mw-mod-cold/src/lib.rs) |  |
| `mw-mod-contract` | 工程合同的接线模块：在世界里认出合同台、检测台和工地台 | [src/lib.rs](../crates/mw-mod-contract/src/lib.rs) |  |
| `mw-mod-datacenter` | 数据中心的算力出口：认出汇聚交换机柜和服务器机柜，按正在跑的机柜数算出给库网多少算力 | [src/lib.rs](../crates/mw-mod-datacenter/src/lib.rs) | kalijerry |
| `mw-mod-decay` | 超重核素热线接进世界和电网：认方块、量转移管、取料出货、申请功率、存读档 | [src/lib.rs](../crates/mw-mod-decay/src/lib.rs) |  |
| `mw-mod-endgame` | 终局设备接线 | [src/lib.rs](../crates/mw-mod-endgame/src/lib.rs) | kalijerry |
| `mw-mod-endgame-site` | 终局设备的站点接线模块：目前接微粒收集器、分层储能塔与天体解析炉 | [src/lib.rs](../crates/mw-mod-endgame-site/src/lib.rs) | kalijerry |
| `mw-mod-factory` | 工厂域：窗口里“放入机器、加燃料、取走成品”的意图、核对与暂存差量 | [src/lib.rs](../crates/mw-mod-factory/src/lib.rs) | kalijerry |
| `mw-mod-highbay` | 立体仓库的接线模块：在世界里认出操作台、堆垛机和货架 | [src/lib.rs](../crates/mw-mod-highbay/src/lib.rs) | kalijerry |
| `mw-mod-tether` | 轨道升降机的接线模块：认出缆绳锚点，按游戏时间把缆段放下来 | [src/lib.rs](../crates/mw-mod-tether/src/lib.rs) | kalijerry |
| `mw-mod-launch` | 发射场的接线模块：在世界里认出发射台、塔架、转运坞和发射控制台，配成一套 | [src/lib.rs](../crates/mw-mod-launch/src/lib.rs) | kalijerry |
| `mw-mod-machine` | 加工机器、熔炉与冷却架接线模块 | [src/lib.rs](../crates/mw-mod-machine/src/lib.rs) | kalijerry |
| `mw-mod-plant` | 巨型工厂厂房的接线模块：在世界里认出厂房终端，成形后按游戏时间运转整厂 | [src/lib.rs](../crates/mw-mod-plant/src/lib.rs) | kalijerry |
| `mw-mod-powerplant` | 大型多方块发电设备的接线模块：大型焚烧炉、大型汽轮机、裂变堆芯、富集燃料堆、等离子涡轮、聚变环、燃料电池，以及厂房尺寸的池式大堆芯与整机汽轮机组 | [src/lib.rs](../crates/mw-mod-powerplant/src/lib.rs) | kalijerry |
| `mw-mod-rail` | 铁路的接线模块：在世界里认出轨道、车站、装卸设备和变电所，交给 `mw-railway` | [src/lib.rs](../crates/mw-mod-rail/src/lib.rs) | kalijerry |
| `mw-mod-reactor` | 游戏中的五行五列棋盘、富集燃料设备和环形机组 | [src/lib.rs](../crates/mw-mod-reactor/src/lib.rs) | kalijerry |
| `mw-mod-seaport` | 港口的接线模块：在世界里认出码头调度台和岸桥，配成航线 | [src/lib.rs](../crates/mw-mod-seaport/src/lib.rs) | kalijerry |
| `mw-mod-thermal` | 锅炉、汽轮机、燃料与可再生发电接线模块 | [src/lib.rs](../crates/mw-mod-thermal/src/lib.rs) | kalijerry |
| `mw-optics` | 激光光路：从激光器沿直线追到工位，算每个工位拿到的光强和精度 | [src/lib.rs](../crates/mw-optics/src/lib.rs) | kalijerry |
| `mw-plant-hall` | 厂房条件与洁净度模型，见 `docs/design/industry-core/circuits.md` 第 2 节 | [src/lib.rs](../crates/mw-plant-hall/src/lib.rs) | kalijerry |
| `mw-plant-line` | 整厂聚合运算：同一厂房里同型号同配方的设备合成工位组整体推进 | [src/lib.rs](../crates/mw-plant-line/src/lib.rs) | kalijerry |
| `mw-plant-parts` | 组件拼成的设备：几种独立方块挨着放就算一组，没有哪一块代表整台 | [src/lib.rs](../crates/mw-plant-parts/src/lib.rs) | kalijerry |
| `mw-plating` | 挂具电镀线的摆法和行车排程：只看一条直线上各槽的先后，不碰世界、物品和机器 | [src/lib.rs](../crates/mw-plating/src/lib.rs) | kalijerry |
| `mw-process-window` | 工艺窗口和数字工艺卡：重点配方有三个可调参数，试产找到窗口后固化成卡 | [src/lib.rs](../crates/mw-process-window/src/lib.rs) | kalijerry |
| `mw-rack` | 通用机柜：把插在机柜里的设备换算成一组汇总数字 | [src/lib.rs](../crates/mw-rack/src/lib.rs) | kalijerry |
| `mw-rack-site` | 通用机柜在世界里的落点：哪些位置是机柜方块、每格插槽里装了什么、哪几格叠成一柜 | [src/lib.rs](../crates/mw-rack-site/src/lib.rs) | kalijerry |
| `mw-radio` | 无线链路规则：塔和塔之间通不通、能传什么、谁干扰谁 | [src/lib.rs](../crates/mw-radio/src/lib.rs) |  |
| `mw-railway` | 铁路货运：铁轨拓扑、闭塞分区、列车编组、装卸和燃料，按坐标和游戏时间推进 | [src/lib.rs](../crates/mw-railway/src/lib.rs) | kalijerry |
| `mw-reactor` | 棋盘式反应堆的发电规则 | [src/lib.rs](../crates/mw-reactor/src/lib.rs) | kalijerry |
| `mw-sea-lane` | 港口航线：两座码头结成一条航线，一艘货船来回跑，岸桥一箱一箱装卸 | [src/lib.rs](../crates/mw-sea-lane/src/lib.rs) | kalijerry |
| `mw-thermal` | 发电、流体预算和日照的整数计算 | [src/lib.rs](../crates/mw-thermal/src/lib.rs) | kalijerry |
| `mw-tolerance` | 机床车间的布局：搬运和换产各要多久，不碰世界、物品和机器 | [src/lib.rs](../crates/mw-tolerance/src/lib.rs) |  |
| `mw-works` | 全厂统筹的规则：统筹台把一张总单拆到同一张库网里的各座厂房，再盯着最慢的一环补产 | [src/lib.rs](../crates/mw-works/src/lib.rs) | kalijerry |
| `mw-yield` | 精密产品的良率：一批里出多少合格品，只由开工时的加工条件决定，不掷随机数 | [src/lib.rs](../crates/mw-yield/src/lib.rs) | kalijerry |

## 电力

| 包 | 做什么 | 入口 | 负责人 |
| --- | --- | --- | --- |
| `mw-gridstore` | 储能、输电容量和功率读数的整数计算 | [src/lib.rs](../crates/mw-gridstore/src/lib.rs) | kalijerry |
| `mw-isotope` | 靶件活化、水池冷却、热室拆解和同位素衰减的规则 | [src/lib.rs](../crates/mw-isotope/src/lib.rs) |  |
| `mw-mod-gridstore` | 储能柜、抽水蓄能电站、输电线缆与电力仪表接线模块 | [src/lib.rs](../crates/mw-mod-gridstore/src/lib.rs) | kalijerry |
| `mw-mod-power` | 电网试点 | [src/lib.rs](../crates/mw-mod-power/src/lib.rs) | kalijerry |
| `mw-mod-storage` | 储能结构的接线模块：成形的储能阵列在电网里登记成一个储能，存量随存档保留 | [src/lib.rs](../crates/mw-mod-storage/src/lib.rs) | kalijerry |
| `mw-power` | 确定性电网：拓扑、分配和结算 | [src/lib.rs](../crates/mw-power/src/lib.rs) | kalijerry |
| `mw-power-opt` | 电网整数调度，支持分组和电量均衡 | [src/lib.rs](../crates/mw-power-opt/src/lib.rs) | kalijerry |
| `mw-river` | 梯级水库的纯规则：来水、蓄水、发电、生态流量、泄洪和泥沙 | [src/lib.rs](../crates/mw-river/src/lib.rs) | kalijerry |

## 物流、库网与自动化

| 包 | 做什么 | 入口 | 负责人 |
| --- | --- | --- | --- |
| `mw-bridge` | 每个团队通道各持有一个 Outbox | [src/lib.rs](../crates/mw-bridge/src/lib.rs) | kalijerry |
| `mw-circuit` | 信号电路的方块与规则：把世界里的方块接到 `mw_signal` 的电路核心上，单机与服务端共用 | [src/lib.rs](../crates/mw-circuit/src/lib.rs) | kalijerry |
| `mw-command` | 指挥台俯视指挥的纯规则：镜头、屏幕射线、框选与区域标记 | [src/lib.rs](../crates/mw-command/src/lib.rs) | kalijerry |
| `mw-controller` | 工厂控制器的运行部分：按游戏时间执行 `mw_program::Program`，在起了名字的方块间搬运 | [src/lib.rs](../crates/mw-controller/src/lib.rs) | kalijerry |
| `mw-crew` | 工程单位：任务规划、飞行机与地面工程车调度 | [src/lib.rs](../crates/mw-crew/src/lib.rs) | kalijerry |
| `mw-filter` | 规则卡片筛选：玩家用几张条件卡片描述“哪些物品放行” | [src/lib.rs](../crates/mw-filter/src/lib.rs) | kalijerry |
| `mw-logistics` | 物流部件：箱子、储罐、物品线和流体线 | [src/lib.rs](../crates/mw-logistics/src/lib.rs) | kalijerry |
| `mw-mod-automation` | 库存预警和路线查询 | [src/lib.rs](../crates/mw-mod-automation/src/lib.rs) | kalijerry |
| `mw-mod-logistics` | 物流管网、箱罐与标签接线模块 | [src/lib.rs](../crates/mw-mod-logistics/src/lib.rs) | kalijerry |
| `mw-mod-vault` | 库网、盘架、存储介质与访问权限接线模块 | [src/lib.rs](../crates/mw-mod-vault/src/lib.rs) | kalijerry |
| `mw-pathfind` | 确定性寻路 | [src/lib.rs](../crates/mw-pathfind/src/lib.rs) | kalijerry |
| `mw-program` | 工厂控制器的程序结构与三种写法的互转 | [src/lib.rs](../crates/mw-program/src/lib.rs) | kalijerry |
| `mw-script` | 玩家脚本筛选：用 Luau 写一个 `accept(item)`，对物品表逐种判定一次，得到放行集合 | [src/lib.rs](../crates/mw-script/src/lib.rs) | kalijerry |
| `mw-signal` | 信号电路的模拟核心：整网信号线、逻辑元件、信号源与受控端 | [src/lib.rs](../crates/mw-signal/src/lib.rs) | kalijerry |
| `mw-steward` | 声明式基地自动化：只提出一批动作，由调用方核对后执行 | [src/lib.rs](../crates/mw-steward/src/lib.rs) | kalijerry |
| `mw-vault` | 库网：联网存储的无图形核心 | [src/lib.rs](../crates/mw-vault/src/lib.rs) | kalijerry |
| `mw-vault-host` | 库网的宿主胶水：一个世界里的盘架与盘、工艺卡、订单、导入导出口和它们的存档域 | [src/lib.rs](../crates/mw-vault-host/src/lib.rs) | kalijerry |
| `mw-vault-site` | 库网在世界里的落点：把方块摆放翻译成 `mw-vault` 能算的布局，并保管盘架里的盘 | [src/lib.rs](../crates/mw-vault-site/src/lib.rs) | kalijerry |

## 农牧与魔法

| 包 | 做什么 | 入口 | 负责人 |
| --- | --- | --- | --- |
| `mw-crops` | 农田与温室的确定性规则 | [src/lib.rs](../crates/mw-crops/src/lib.rs) | kalijerry |
| `mw-culture` | 培养罐、实验室队列和性状预览的规则 | [src/lib.rs](../crates/mw-culture/src/lib.rs) | kalijerry |
| `mw-genome` | 性状、环境门槛和整件产量的共用规则 | [src/lib.rs](../crates/mw-genome/src/lib.rs) | kalijerry |
| `mw-husbandry` | 蜂箱、畜栏和档案产出的确定性规则 | [src/lib.rs](../crates/mw-husbandry/src/lib.rs) | kalijerry |
| `mw-magic` | Essence line: the optional second progression route (成分、环境场、结构布局). | [src/lib.rs](../crates/mw-magic/src/lib.rs) | kalijerry |
| `mw-mod-culture` | 培养罐和实验室共享站点仓库、分路限功率，批次输入由规则库一次扣除 | [src/lib.rs](../crates/mw-mod-culture/src/lib.rs) | kalijerry |
| `mw-mod-farm` | 田地、相邻杂交、温室和野生植物 | [src/lib.rs](../crates/mw-mod-farm/src/lib.rs) | kalijerry |
| `mw-mod-husbandry` | 一座木蜂箱、一格成年家畜栏与生物模拟舱，共用按件预留的产物仓 | [src/lib.rs](../crates/mw-mod-husbandry/src/lib.rs) | kalijerry |
| `mw-mod-magic` | 成分锅与仪式的宿主接口 | [src/lib.rs](../crates/mw-mod-magic/src/lib.rs) | kalijerry |
| `mw-rites` | 仪式规则 | [src/lib.rs](../crates/mw-rites/src/lib.rs) | kalijerry |

## 物理与载具

| 包 | 做什么 | 入口 | 负责人 |
| --- | --- | --- | --- |
| `mw-fleet` | 车队：把世界里相连的方块变成载具，停稳后再放回去 | [src/lib.rs](../crates/mw-fleet/src/lib.rs) |  |
| `mw-forge-ring` | 熔星炉外面能走人的大环：摆在哪、怎么转、铺什么方块 | [src/lib.rs](../crates/mw-forge-ring/src/lib.rs) | kalijerry |
| `mw-mod-blast` | 爆炸域：引信、连锁和冲击波，状态域 `base:blast` v1 | [src/lib.rs](../crates/mw-mod-blast/src/lib.rs) | kalijerry |
| `mw-mod-voxel-sim` | 物理域：流体与下落、支撑的待查队列、到期时刻和欠时，状态域 `base:voxel_sim` v1 | [src/lib.rs](../crates/mw-mod-voxel-sim/src/lib.rs) | kalijerry |
| `mw-motion` | 会动的空间：给定游戏时间，直接算出它在哪、转到哪、有多快 | [src/lib.rs](../crates/mw-motion/src/lib.rs) | kalijerry |
| `mw-passengers` | 生物和没人开的小载具在会动的空间里：踏上甲板、站在上面、滑动、离开 | [src/lib.rs](../crates/mw-passengers/src/lib.rs) |  |
| `mw-physics` | 底座统一物理规则库：多星球重力场、固定时间步、参考系惯性项与共享契约类型 | [src/lib.rs](../crates/mw-physics/src/lib.rs) | HOTXIANG |
| `mw-ring` | 环面坐标：把一座竖直大环的整张表皮摊平成两个方向都首尾相接的方格地 | [src/lib.rs](../crates/mw-ring/src/lib.rs) | kalijerry |
| `mw-space` | 附着空间：主世界之外、自带一套静止方块格子的空间，例如能走上去的大环和载具 | [src/lib.rs](../crates/mw-space/src/lib.rs) | kalijerry |
| `mw-space-fall` | 附着空间（轨道大环、旋转居住舱、方块载具）重力方块真实物理下落纯规则库 | [src/lib.rs](../crates/mw-space-fall/src/lib.rs) | kalijerry |
| `mw-space-store` | 附着空间里的方块：存放、成批搬运和存档 | [src/lib.rs](../crates/mw-space-store/src/lib.rs) | kalijerry |
| `mw-space-walk` | 人在附着空间里：看到什么方块、跟着谁走、怎么上下、被撞到怎么让开 | [src/lib.rs](../crates/mw-space-walk/src/lib.rs) |  |
| `mw-tether` | 轨道升降机的规则：缆绳分段试验和下放、爬升器班次、沿线供能 | [src/lib.rs](../crates/mw-tether/src/lib.rs) | kalijerry |
| `mw-vehicle` | 方块拼成的载具：把一堆方块当成一个有重量、重心、浮力和升力的整体来推进 | [src/lib.rs](../crates/mw-vehicle/src/lib.rs) |  |
| `mw-vehicle-plan` | 现成载具的图纸：每种车由哪些方块拼成，对应哪件“整车”物品 | [src/lib.rs](../crates/mw-vehicle-plan/src/lib.rs) |  |

## 性能与诊断

| 包 | 做什么 | 入口 | 负责人 |
| --- | --- | --- | --- |
| `mw-bench` | 无图形模拟部件的回放与基准约定 | [src/lib.rs](../crates/mw-bench/src/lib.rs) | kalijerry |
| `mw-crashdump` | 崩溃时的内存转储（minidump），仅用于本地调试 | [src/lib.rs](../crates/mw-crashdump/src/lib.rs) | kalijerry |
| `mw-mcp` | MCP（模型上下文协议）服务：把游戏内探针的遥测数据与代理控制工具交给 AI | [src/lib.rs](../apps/mw-mcp/src/lib.rs) | kalijerry |
| `mw-playtest` | 真实玩家试玩系统的纯数据契约包 | [src/lib.rs](../crates/mw-playtest/src/lib.rs) |  |
| `mw-rehearsal` | 离线预演：把工厂拍成一份只读快照，在另一处用**同一套工业规则**往后推演 | [src/lib.rs](../crates/mw-rehearsal/src/lib.rs) | kalijerry |
| `mw-rehearsal-web` | 浏览器里的离线预演：C 接口，不需要 `wasm-bindgen`，接线见 `web/rehearsal-worker.js` | [src/lib.rs](../apps/mw-rehearsal-web/src/lib.rs) | kalijerry |
| `mw-sampler` | 进程内采样器：按固定频率记下正在占用处理器的线程的调用栈 | [src/lib.rs](../crates/mw-sampler/src/lib.rs) |  |
| `mw-seed-preview` | 浏览器里的种子预览：编成 WebAssembly，按世界种子返回俯视地图瓦片 | [src/lib.rs](../apps/mw-seed-preview/src/lib.rs) | kalijerry |
| `mw-stack` | 抓取当前线程的调用栈地址，写成与机器无关的“模块＋偏移” | [src/lib.rs](../crates/mw-stack/src/lib.rs) | kalijerry |
| `mw-symbolize` | 把崩溃报告、采样结果或一串地址还原成函数和行号 | [src/main.rs](../apps/mw-symbolize/src/main.rs) | kalijerry |
| `mw-symbols` | 用归档的符号文件把地址还原成函数、源码文件和行号（含内联展开） | [src/lib.rs](../crates/mw-symbols/src/lib.rs) | kalijerry |
| `mw-telemetry` | 运行时遥测：帧时间、分段耗时、计数器、日志环和系统参数 | [src/lib.rs](../crates/mw-telemetry/src/lib.rs) | kalijerry |
| `mw-trace` | 时间线录制：每个线程把“从何时到何时做了什么”写进自己的环形缓冲，随时可以取出最近几秒 | [src/lib.rs](../crates/mw-trace/src/lib.rs) | kalijerry |
| `mw-trace-model` | 把一份时间线录制整理成能看、能比的样子：泳道与嵌套、每帧每段的自身耗时、卡顿归因、两份录制对比；另有两次运行的逐刻状态比对（`states`） | [src/lib.rs](../crates/mw-trace-model/src/lib.rs) | kalijerry |

## 网页控制台

| 包 | 做什么 | 入口 | 负责人 |
| --- | --- | --- | --- |
| `mw-console` | 网页控制台的指令与校验规则 | [src/lib.rs](../crates/mw-console/src/lib.rs) | kalijerry |
| `mw-console-alerts` | W2 告警计划 | [src/lib.rs](../crates/mw-console-alerts/src/lib.rs) | kalijerry |
| `mw-console-auth` | 网页控制台的配对与设备状态 | [src/lib.rs](../crates/mw-console-auth/src/lib.rs) | kalijerry |
| `mw-console-gateway` | 网页控制台网关 | [src/lib.rs](../crates/mw-console-gateway/src/lib.rs) | kalijerry |
| `mw-console-series` | 网页控制台的滚动稀疏整数统计 | [src/lib.rs](../crates/mw-console-series/src/lib.rs) | kalijerry |
| `mw-console-server` | 独立运行的网页控制台网关程序 | [src/main.rs](../apps/mw-console-server/src/main.rs) | kalijerry |
