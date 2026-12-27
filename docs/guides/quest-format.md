# 任务书章节文件

任务书由几层章节文件叠成：底座默认、各玩法包默认、世界的自定义层。后面的层按标识覆盖前面的层。规则和数据形状在 [`mw-quest`](../../crates/mw-quest/src/lib.rs)，一层对应 `Layer`。服务端接线在 `network/src/authority/quest/`，游戏内编辑在另外的单子里做，见总单 #4822。

## 一个文件

```json
{
  "chapters": [
    {"id": "base:start", "title": {"zh": "起步", "en": "Start"}, "group": "底座", "icon": "workbench", "order": 0}
  ],
  "quests": [
    {
      "id": "base:first_furnace",
      "chapter": "base:start",
      "title": {"zh": "第一座熔炉", "en": "First furnace"},
      "desc": {"zh": "熔炉解开金属。", "en": "A furnace opens up metals."},
      "pos": [2, 0],
      "requires": ["base:wooden_pick"],
      "tasks": [{"type": "craft", "item": "furnace"}],
      "rewards": [{"type": "item", "item": "coal", "count": 8}]
    }
  ]
}
```

- 标识写作 `包名:名称`，全书唯一。进度按任务标识记，改标题、位置和奖励都不丢进度。
- 物品和方块用游戏里的物品键（`furnace`、`iron_ingot`），不带 `base:`；维度写 `base:far` 这样的维度键。
- `title`、`desc`、`group` 可以只写一句话，也可以按语言分开。默认内容中英都写。
- `pos` 是节点图上的格子位置。
- `requires` 可以指向别的章节。`need` 写 1 表示任一前置即可，不写表示全部。
- `optional` 不计入章节进度；`hidden` 解锁前不显示；`repeat_ms` 是完成后隔多少游戏毫秒重新开始。

## 完成条件

一个任务的全部条件都达到才算完成。`count` 不写是 1。`item`、`block`、`mob` 可以写一个键名，也可以写几个互相顶替的键名。

| `type` | 字段 | 含义 |
| --- | --- | --- |
| `have` | `item`、`count` | 背包里同时持有，不收走；达到过就一直算数 |
| `submit` | `item`、`count` | 交出并收走，可分多次、多人凑齐 |
| `craft` | `item`、`count` | 解锁后合成 |
| `place` / `break` | `block`、`count` | 解锁后放置或挖掘 |
| `kill` | `mob`、`count` | 解锁后击败 |
| `visit` | `dimension`、`at`、`radius` | 到过某维度；`at` 写 `[x, z]` 时要走到附近 |
| `signal` | `key`、`count` | 玩法包上报的计数（产量、成形、研究等），键名由上报方约定 |
| `check` | 无 | 玩家自己勾选 |

## 奖励

`{"type":"item","item":…,"count":…}`、`{"type":"xp","amount":…}`、`{"type":"coins","amount":…}`，以及多选一 `{"type":"choice","options":[{"item":…,"count":…}]}`。进度全队共享，奖励每人各领一份。默认任务的奖励不要给主线下一步必须自己做出的首件。

## 自定义层

同样的写法，多两个字段：

```json
{
  "drop_defaults": false,
  "remove": ["base:first_furnace", "industry:steam"],
  "chapters": [],
  "quests": []
}
```

- 新增：写一个新标识。
- 修改：写同一个标识，整条替换。
- 删除：标识写进 `remove`；删章节连它的任务一起删。
- 整套换掉：`drop_defaults` 写 `true`。

写错不会让世界打不开：有问题的条目会被忽略或绕开，并给出说明（缺前置则去掉该前置，前置成环则清掉环上一个任务的前置）。认不出的字段按整个文件写错处理。

## 默认章节放哪

`crates/mw-packs/data/quests/<包>/<任意名>.json`。`<包>` 是 `base` 或 `mw-packs` 的特性名（`machine`、`vault`、`magic`……），没启用的包整层不装。加文件即生效，不用登记。装载入口是 `mw_packs::quests::default_layers`。

改完跑：

```bash
MW_WRITE_QUESTS=1 cargo test --manifest-path client/Cargo.toml -p mw-play --test quest_data
```

它核对全部默认任务：断链、成环、物品不存在、生存里拿不到、重复标识，并把每个章节写成表放进 `docs/design/quests/`、打印各章节任务数。不带 `MW_WRITE_QUESTS` 时只核对，表过期会失败。

## 服务端

世界的自定义层是世界目录里的 `quests.json`，格式和默认章节相同，开服时读一次。写错时忽略整个文件并在日志里说明。

进度按队伍记在世界里，没入队的玩家各记各的，入队时并进队伍。挖掘、放置、手工合成和近战击败在命令成功时记；持有物品、到达位置和可重复任务的冷却每秒巡查一次。领奖和交付同背包改动一起写进交接日志。

还没接的：工分奖励（领取时不发）。

服务端现在上报的信号（其他键名还不会被记上）：

- `vault:order_done`：玩家在终端下的库网订单做完时记一次。服务重启前下的单不记。
- `magic:rite_grow`、`magic:rite_calm`、`magic:rite_wet`、`magic:rite_refill`、`magic:rite_harvest`、`magic:rite_tempo`、`magic:rite_echo`：环境祭台成功施一次对应仪式记一次，记给按按钮的人的队伍。`rite_wet` 是引水仪式。
- `village:traded`：和村民成交一次记一次。只算某一张货单时用 `village:traded/<货单标识>`，标识见 `crates/mw-village/data/offers.json`。
- `village:settled`：请来一位村民入住记一次。
- `voyage:cargo_landed`：货运到家按份数记。发射台是全服共有的，到货时在线的每个队伍各记一份。
- `expedition:order_done`：放入材料后废城的一张工程单（复明或排水）交齐，记给放入最后一批的人的队伍。
- `combat:elite_killed`：击败带词缀的精英怪（近战或弓弩）。
- `combat:hound_tamed`：把一只没驯过的工作犬驯熟。

击败类条件（`kill`）近战和弓弩都算。
