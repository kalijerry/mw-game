# 任务书章节文件

任务书由几层章节文件叠成：底座默认、各玩法包默认、世界的自定义层。后面的层按标识覆盖前面的层。规则和数据形状在 [`mw-quest`](../../crates/mw-quest/src/lib.rs)，一层对应 `Layer`。服务端接线和游戏内编辑在另外的单子里做，见总单 #4822。

## 一个文件

```json
{
  "chapters": [
    {"id": "base:start", "title": {"zh": "起步", "en": "Start"}, "group": "底座", "icon": "base:workbench", "order": 0}
  ],
  "quests": [
    {
      "id": "base:first_furnace",
      "chapter": "base:start",
      "title": {"zh": "第一座熔炉", "en": "First furnace"},
      "desc": {"zh": "熔炉解开金属。", "en": "A furnace opens up metals."},
      "pos": [2, 0],
      "requires": ["base:wooden_pick"],
      "tasks": [{"type": "craft", "item": "base:furnace"}],
      "rewards": [{"type": "item", "item": "base:coal", "count": 8}]
    }
  ]
}
```

- 标识写作 `包名:名称`，全书唯一。进度按任务标识记，改标题、位置和奖励都不丢进度。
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
