# 关键数据流

五条主线，都以 main 的代码为准，函数名可在对应包里直接搜到。单人和联机走同一条路：单人是本进程里开一个权威服务（`mw-local-host`），客户端经进程内会话连上去。

## 1. 启动到进入世界

```mermaid
sequenceDiagram
  participant U as 玩家
  participant D as mw-desktop
  participant H as mw-local-host (LocalHost)
  participant A as mw-network 权威服务
  participant P as mw-play (VoxelGame)
  U->>D: 运行 mw-game
  D->>D: voxel_app::run 打开窗口，加载材质包，显示标题菜单
  U->>D: 新建世界 / 继续游戏
  D->>D: hosting::route 判断：归本地宿主则直接开，没有存档则新建
  D->>H: LocalHost::open 拿存档锁和房主票据，装配 AuthorityService，开推进线程
  D->>P: VoxelGame::open_remote_with_budget（模型、区块源、视距、玩法包）
  D->>A: NetSession::connect_local 进程内会话，不经套接字与加密
  A-->>P: 入场：出生点、权威位姿、玩法包清单
  D->>D: 每帧采样输入，调用 frame / frame_with，结果交给渲染器
```

要点：
- 世界目录在用户数据目录的 `worlds/` 下，旧版单一目录 `voxel-world` 仍会列出；`MW_SAVE_DIR` 可改目录，`MW_SEED` 指定新世界的种子。
- 新建世界由服务端的 `create_world_with` 生成，`mw_local_host::create` 随即登记为归本地宿主（世界元数据记录 `local_host`）。
- 有 `world.txt` 却没有该登记的是旧单机世界，`route` 拒绝打开，文件原样保留。没有可写的存档目录时开不了单人世界。
- 玩法包由世界记录决定：本地宿主只装世界启用的包（`requirements()`），客户端按同一清单装配（`pack_config_from_requirements`）。

## 2. 区块流式加载

```mermaid
flowchart LR
  eye[玩家眼位] --> upd[ChunkStreamer::update]
  upd --> plan[加载规划: 该加载 / 该卸载]
  plan --> req[RemoteChunkSource 向会话要区块]
  req --> srv[服务端: 授权与视距检查，有存档读存档，否则 mw-worldgen 生成]
  srv --> wire[mw-wire 增量帧发回]
  wire --> gen[工作线程 算光照 5x5x5 快照 / 生成网格]
  gen --> out[StreamUpdate: meshes + removed]
  out --> gpu[mw-graphics 按修订号上传 / 释放]
```

要点：
- 区块的生成与存取只在服务端（`mw-network` 缺块才调用 `mw-worldgen`）；客户端的 `ChunkStreamer` 只缓存和网格化收到的区块，接入点在 `dimension_remote.rs`。
- 工作线程做光照和网格，主线程只做放入世界与收取结果。光照结果与线程数无关。
- 按环带（`LodRing`）选细节层级，远处用粗网格，接缝由 `CoarseView` 处理。
- 已知问题：新区块批量到达时主线程有帧时间尖刺（Issue #555），在途修复是按时间预算处理。

## 3. 挖掘、放置方块

```mermaid
sequenceDiagram
  participant Pl as mw-player
  participant G as VoxelGame（客户端）
  participant N as mw-net 会话
  participant S as 权威服务
  participant T as 地形域（唯一写格子）
  Pl->>G: FrameOutput.mining = Break(cell) / action = Place(cell)
  G->>G: 预测：客户端缓存上临时显示，可回滚
  G->>N: 命令（带预测号与操作号）
  N->>S: 入队
  S->>T: 核对触达、库存与修订，check / apply / commit
  S-->>N: 回执与区块增量（ChunkDelta）
  N-->>G: 确认或回滚预测，更新区块与网格
  G-->>Pl: 下一帧的 FrameOutput（网格增删、提示、opened、opened_vault）
```

要点：
- **玩家和客户端不写世界**，只输出命令和预测；远端帧（`remote_step.rs`）只做输入、位置与方块预测和网格更新。权威写者是服务端。
- 背包、消耗和掉落由服务端结算。
- 右键机器返回 `opened`，右键库网终端返回 `opened_vault`，桌面端据此打开界面。

## 4. 机器生产与电网

```mermaid
flowchart TB
  tick[权威服务推进线程] --> ind[mw-factory-host Industry 按游戏时间推进]
  ind --> plant[Plant: 机器批次与进度]
  plant --> auto[完工和到货后按库存自动排单]
  auto --> grid
  ind --> grid[mw-power 电网: 拓扑 分配 结算]
  ind --> belts[传送带与流体管 同一个钟]
  plant -- PowerClient --> grid
  plant <-- MachineFace --> belts
  wells[wells: SourceGate 抽取设备] --> plant
  view[客户端窗口] -. MWF1 / MWG1 查询 .-> ind
```

要点：
- 工业只认游戏时间，相同输入在不同推进频率、线程数下得到相同的工业状态。
- 机器、传送带、流体管同一个钟推进（Issue #108“统一 tick 驱动”仍在收尾）。
- 电网每次推进先按优先级分配，再按毫秒结算能量；设备拿不到满额电就停，停工原因可读。
- 流体田：抽取设备每 10 秒周期向 `wells` 要量，`Ledger::draw` 扣储量；储量走存档域 `fluid-fields`。
- 当前自动排单是“有料就开工”的简化版；按工艺卡预估缺料并调度的自动制作是 Issue #192。

## 5. 存档

```mermaid
flowchart LR
  tick[LocalHost 推进线程] -->|每 30 秒，只算没暂停的时间| save[权威服务存档]
  exit[LocalHost::close 正常退出] --> save
  save --> mod[改过的区块]
  save --> meta[元数据: 种子、出生点、方块名称表]
  save --> st[StateStore 按域名存状态]
  st --> dom[机器、电网、管线、库网、流体田等域，各自实现 Persist]
  mod --> rf[区域文件 8x8x8 区块 游程编码 带校验 整体换名]
```

要点：
- 退出顺序固定：断开会话并等它的线程结束，停推进，存档，等权威线程结束，备份（保留 5 份），放开存档锁。
- **只存玩家改过的区块**，其余由种子重新生成；因此“生成器版本”必须稳定，换算法等于改旧世界（`mw-oredist` 的“新世界预设”就是为此留的）。
- 方块在存档里写**名称**，读档按名称换成当前编号；名称表只增不改。
- 方块以外的状态按“域名”整体存取（带校验，换名写入，坏文件改名留存），持有者实现 `Persist`。
- 机器读档采用“先停放，方块出现时取走”：不必等区块加载。
