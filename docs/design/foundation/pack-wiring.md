# 统一的玩法包接线接口

状态：已确认方向（Jerry 2026-12-20），骨架与农耕试点随本文合入。起因见 Issue #1396、#1397。

## 1. 现状的问题

- 同一个包要接两遍：单机在 `client/play`（`GameplayPack`、`pack_manifests_for`、`append_builtin_packs`），服务端在 `network/src/authority/pack_wire.rs` 与各包 `on/off` 目录，无窗口宿主在 `apps/mw-headless` 的 `manifests.rs`。包清单有三处手抄。
- 工厂线（机器、电力、物流、库网、结构）只在单机接入，服务端没有。
- 新增一个包要改十几个文件，漏改一处就是单机与联机行为不一致。

## 2. 目标与不变量

- 一个包的“宿主无关部分”只写一次：方块、物品与配方、生物种类、存档域、清单。单机和服务端各留一层薄适配，只做世界读写与界面。
- 清单从单一注册表生成，宿主不再手抄。
- 玩法与存档不变：包标识、存档域名、物品与方块编号顺序保持，旧档可读。
- 依赖单向：`mw-mod-*` 不依赖注册表，注册表依赖它们，宿主依赖注册表。

## 3. 接口

新包 `crates/mw-packs`，归入编排层（与 `mw-actions` 同层，接线模块不得反向依赖它）。依赖 `mw-runtime`、`mw-items`、`mw-world` 与各 `mw-mod-*`（按特性开关）。

- `PackContent`：一个包的静态内容声明。方法 `register_blocks`、`ensure_blocks`（补登记，保留已有编号）、`append_items`（追加物品与配方，旧编号不变）、`actor_kinds`。全部有默认空实现。
- `PackEntry`：`PackManifest` 加 `&'static dyn PackContent`。清单取各 `mw-mod-*::MANIFEST`（模块拥有自己的清单），它是存档记录和联机握手的依据，标识与版本沿用历史取值。
- `PackRegistry`：按固定顺序保存条目；`manifests()`、`get(id)`，以及按 `PackPlan` 汇总的 `append_items`、`ensure_blocks`、`register_blocks`、`actor_kinds`。只有计划里的包出力；顺序只能在末尾追加，因为它决定物品与生物编号。
- `builtin()`：唯一登记处。每个包一个文件实现 `PackContent`，在 `builtin.rs` 加一行，以包特性开关编译。纯底座编译得到空注册表。

规则逻辑仍留在各 `mw-mod-*::host`（宿主无关），`mw-packs` 里每个包只是十几行的转接，不含规则。

## 4. 分层决定

接线模块不能依赖编排层，所以 trait 不放进 `mw-mod-*`，由 `mw-packs` 里的转接文件调用各包 `host`。`tools/foundation_rules.py` 因此把 `mw-packs` 加入编排层，并允许编排层引用只依赖 `mw-runtime` 的静态清单包 `mw-pack-host`。

## 5. 运行期钩子（后续块）

物理材质声明、配对覆盖冲突仲裁、权威受力请求契约与 #1047 ABI 映射见[物理模组公共接口与接入指南](physics-mod-api.md)。

内容声明之外，运行期还有两类宿主相关行为，分别处理，不在首个 PR 里：

- 单机的 `GameplayPack`（每帧推进、使用方块回退、准星信息）保留为单机适配层，由注册表的条目构造，不再由 `append_builtin_packs` 硬编码。
- 服务端的各包宿主（`FarmServer` 等）继续存在，装配入口改为遍历注册表。两侧共用的世界读写抽象沿用各 `host` 里的 `Grid`、`Env` 一类接口。
- 工厂线在服务端的接入，沿用服务端已有的“计划 → 模块集”入口：条目增加 `install(&mut ModuleSet)`，把现在单机 `production.rs` 里手写的模块列表挪过来。

### 自定义服务端包（#4049、#4432）

接口在 `crates/mw-packs/src/server.rs`：`ServerPack`、`PackWorld`、`Handled`、`PackTx`、`PendingTx`。开服时把 `ServerPacks` 放进 `AuthorityConfig::server_packs`，单机进程内本地服用 `LocalHost::open_with_packs`。接线在 `network/src/authority/pack_wire/{content,view,hooks,actor_hooks}.rs`。

- 内容（单格方块、物品与配方、生物种类）接在全部内置包之后，旧编号不变。生物种类名只能用 `base:` 命名空间（生物台账的限制），不能重名。
- `on_use_block`（主手右键）和 `on_break_block` 在权限、领地、触达与视线核对之后调用，按清单依赖顺序问到第一个 `Consumed`。掉落、提示和生物移动只在有包答 `Consumed` 时生效；挖掘被接管时不产出默认掉落。
- `on_attack_actor`（`Attack` 命令）和 `on_use_actor`（`TendAnimal`、`FeedHound` 命令）只在目标够得着、且眼睛到它身上没有方块遮挡时调用。内置生物和自定义生物都问；答 `Ignored` 走默认接线。挥击冷却和打敌怪同一节拍（装了战斗包时共用记录），冷却中直接拒绝，不问包。
- `step` 每个固定步长、每个维度调一次，世界暂停时不调。各包分开结算：返回 `Err` 或步长掉落溢出时自动回滚该包本步事务，丢弃改动并记日志。步长里没有发起人和操作位置，掉落用 `drop_item_at`，提示用 `tell_player`。
- 两阶段事务一致性（`PackTx` / `PendingTx`）：宿主在每次回调或 `step` 前调用 `ServerPack::begin(tx)`，返回 `PendingTx`。若回调返回 `Err`，或回调返回 `Consumed` / `Ignored` 后宿主因掉落溢出（`DROP_CAP`）、背包已满、默认规则拒绝等原因未完成提交，丢弃 `PendingTx` 会按参与顺序逆序自动调用 `rollback(tx)`（包括先答 `Ignored` 的包）；只有宿主确认世界、掉落、提示与默认分支均已落地后才调用 `commit(tx)`。
- `PackWorld` 读方块、按编号或区块查活跃生物、改位姿（目标区块须已载入）、掉落、提示。第一版不开放生成生物和伤害玩家。
- 客户端装配与交互已打通：通过 `pack_config_from_requirements_with`、`LocalHost::open_with_packs`、`CustomPacks` / `Headless::open_packs` / `Stepper::open_packs` 挂载客户端自定义包并校验清单一致性；`client/play/src/remote/attack.rs` 与 `custom.rs` 对自定义生物发出 `Attack` / `TendAnimal` 命令，对自定义方块或空手/工具点内置方块发出 `UseBlock` 命令；`mw-sandbox`、`mw-actions` 与 `client/play`（`Bindings`、手持、掉落与准星信息）支持带命名空间的自定义方块物品（如 `包名:名称`）直接与同名方块互映射并放置。
- 卸载与恢复：以 `MissingPackPolicy::KeepDormant` 卸下自定义包后可正常开服与保存，该包记入 `dormant_packs()` 且不再进入联机必需清单；重新装配后自动退出休眠，先前放置的方块与存档记录可恢复并继续响应回调。
- 独立端到端验收：`network/tests/custom_pack_e2e/` 使用完全独立于内置玩法的示例模组 `lantern` 跑通「安装 → 注册物品/方块/生物 → 合成 → 放置 → 多人并发操作 → 宿主拒绝回滚（`Consumed` / `Ignored` / `step`）→ 保存 → 重启 → 卸载 → 恢复」；`client/glue/tests/hosted/creatures/custom_pack.rs` 覆盖客户端命名空间物品放置。
- 仍留待后续（#1047 等）：动态运行期加载、多格/状态族自定义方块及玩家伤害/生成生物能力。

## 6. 迁移拆分（可并行）

| 块 | 范围 | 依赖 |
|---|---|---|
| A 骨架与试点 | `mw-packs`、农耕内容声明，单机与服务端改用 | 本 PR |
| B 畜牧、战斗内容声明（已做：`husbandry`、`combat` 特性，顺序农耕、畜牧、战斗） | 同农耕做法：物品、方块、生物种类迁入注册表，去掉服务端 `append_items/prepare_blocks/actor_kinds` 与单机 `register_*` 的重复 | A |
| C 清单单源（已做） | 注册表生成 `pack_manifests_for`、握手清单、`mw-headless` 的 `manifest_for`；`mw-pack-host` 的 `BUILTINS` 与各 `*_MANIFEST` 删除，以 `mw-mod-*::MANIFEST` 为准 | A |
| D 单机装配（已做） | 开关到包标识的映射只在 `PackConfig::enabled_ids` 写一次；`pack_manifests_for` 与 `append_builtin_packs` 都从它出发，按注册表顺序装配。`GameplayPack` 仍在 `mw-play`（它依赖客户端类型，不能进 `mw-packs`），由 `packs::adapter(包标识)` 的一张表构造。工厂线还没有单机玩法包实例，留给 G | B、C |
| E 工厂线内容声明 | 机器、电力、物流、结构、流体、库网的方块、物品、配方入注册表（`mw-content` 已是共享数据）。已做：`BlockStage` 分阶段登记保持旧方块编号，`append_late_items` 接分片物品，单机 `registry_setup` 已改用，编号一致性测试在 `client/play/tests/pack_registry_order.rs` | A |
| F 工厂线服务端 | 实际形态：单机的工厂是宿主胶水而非 ModuleSet 模块，所以先抽出编排层 `mw-factory-host`（F1，单机与服务端共用 `Industry`、`FactoryState`、`on_events`、`advance`），服务端 `authority/factory.rs` 持有它并镜像地形（F2：喂方块事件、按游戏时间推进、存档域随批次写出）；窗口与命令协议、拆机货物落成掉落物、底座箱子接入物流为 F3 | E |
| G 工厂线单机迁移 | `production.rs`、`factory_state` 改经条目 `install`，今天已接的工业接线（#1427 至 #1438）行为不变 | E、F |

B、C、E 互不依赖，可同时做。D、F、G 各自等前置合入。每块都要保持玩法与存档不变，并带单机与服务端一致性测试。

## 7. 验证

- 每块：`cargo test -p mw-packs`、`client` 的 `mw-play`、`network` 全量测试，`python3 -B tools/check_structure.py`、`tools/check_packs.py`。
- 注册表测试：只有计划里的包出力；标识唯一；条目顺序固定。
- 旧档：单机旧存档在服务端以同一计划打开，物品与方块编号不变（B 起加回归测试）。

## 8. 风险

- 两套清单已收敛为 `mw-mod-*::MANIFEST`。存档的包记录只含标识与版本，两套一致，所以旧档不受影响；唯一差别是 `domains`：旧清单写盘域名（`farm_plots` 等），模块清单写模块登记标识（`base:farm` 等）。`domains` 只用于装配时的冲突检查，不参与存档读写，写盘域名仍由宿主适配层持有，未改。无窗口宿主按模块标识选清单靠 `domains`，所以模块清单必须列全自己的登记标识（有测试核对）。
- 物品与生物编号依赖追加顺序，注册表顺序必须与现有服务端顺序一致（农耕、畜牧、战斗）。
