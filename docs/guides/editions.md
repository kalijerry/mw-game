# 完整版和轻量版

两个版本共用机器、材料、方块和代码，只在数据上不同。建世界时二选一，之后不能改。代码入口是 [`mw_packs::edition`](../../crates/mw-packs/src/edition.rs)，总单 #4832。

完整版就是现有数据，没有任何覆盖。轻量版只写相对完整版的差异，放在 `crates/mw-packs/data/editions/light/`。

## 版本怎么选、记在哪

- 建世界时定：服务端库用 `NewWorldSpec::edition`，独立服务端在第一次启动前改 `server.txt` 的 `edition`。
- 记在存档的玩法包清单里（轻量版多一项 `edition_light`），开服时按它装配，进服时随清单下发，客户端装同一版配方。
- 轻量版要求启用工业玩法包。

## 配方差异

`recipes/` 下按主题分文件，每个文件：

```json
{
  "remove": ["配方标识"],
  "replace": [{"id": "已有标识", "station": "workbench", "output": {"item": "base:x"}, "shapeless": ["base:y"]}],
  "add": [{"id": "新标识", "output": {"item": "base:x", "count": 2}, "shapeless": ["base:y"]}]
}
```

- 三项都可省略，配方条目的写法和现有配方表一样。
- `replace` 整条替换，位置不变；`add` 不能用已有标识。
- `remove`、`replace` 指向不存在的标识会装配失败，完整版改名后这里要跟着改。
- 新文件要在 `edition.rs` 的 `LIGHT_RECIPES` 加一行，并写明它需要哪个玩法包（空串表示总是应用）。可关的玩法包（库网、农耕、畜牧、战斗）的差异要单独成文件。
- 解锁顺序由配方决定，没有另外的解锁表。

覆盖只管物品配方表。写死在代码里的数值（营火、砂床、库网盘架等）不在内，需要时单独开单挪进数据。

## 任务层、终局目标和规则

`quests/` 下每个文件是一层任务书（写法见[任务书章节文件](quest-format.md)），加文件即生效，不用登记，按文件名排序叠加。`00_reset.json` 排最前，丢掉完整版的默认任务，轻量版的任务书全部自己写；标识一律写成 `light:名称`。叠加顺序：底座 → 各玩法包 → 版本层 → 世界自定义。任务书接服务端（#4824）之前任务层还没有读取方。

`edition.json` 写终局任务标识和规则开关，读法是 `Edition::settings()`，不认识的键报错：

```json
{"goal": null, "rules": {}}
```

要加一个按版本的规则时，在 `edition/settings.rs` 的 `Rules` 加字段，默认值等于完整版现在的行为；服务端和客户端按本局版本读它。

现有规则开关：`chain_mining`（按住键的连锁挖掘），轻量版开。
