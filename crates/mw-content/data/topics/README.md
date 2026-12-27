# 按主题登记新内容

每个主题一个文件 `<主题>.json`（小写英文加下划线），只写自己的。没有的字段不用写。新增文件不用改任何代码。

```json
{
  "names": { "物品键": "中文名" },
  "retired": ["不再登记成物品的键"],
  "unbuilt": ["停用且连方块也不登记的键"],
  "flare": ["火炬烧掉的气体或油类"],
  "dump_fluids": ["处理炉处理的废液"],
  "dump_items": ["处理炉处理的固体"],
  "given": [["物品键", "World", "说明的语言条目后缀"]],
  "fluids": ["新流体键"],
  "machines": [{ "block": "base:方块名", "station": "工位", "tier": 6, "slots": 1, "width": 1, "input_cap": 64, "output_cap": 64, "tanks_in": [4000], "tanks_out": [] }],
  "fluid_recipes": [{ "key": "配方名", "station": "工位", "inputs": [["water", 1000]], "outputs": [["steam", 1000]], "time_ms": 4000, "energy": 0 }],
  "tools": [{ "block": "base:方块名", "kind": "工具类别" }]
}
```

流体配方可加 `flush_ms`：会在釜里留残料的配方写清洗毫秒数，同一台设备换做另一条带残料的配方时，这批多花这么久。写了 `standoff: true` 的配方，机器周围 4 格内挤着别的机器且没有土堤相隔时不开工。

键不带 `base:` 前缀。新条目不要再往 `data/names-zh.json`、`data/disposal.json`、`data/fluids.json` 和 `src/shard_items/retired.rs` 里加；改、删已有条目仍在原处改。同一个键登记两次（两个主题之间，或和主表之间）会在读取和单元测试里报错。

`given` 是配方表之外由世界、工厂和站点直接给的料，大类写 `Mine`、`World`、`Structure`、`Mob`、`Farm`、`Interact`、`Plant` 之一。不要再往 `client/play/src/sources/given.rs` 的旧表里加。新设备和流体配方同理，写本主题的 `machines`、`fluid_recipes`，不再新建 `data/*.json` 去登记到 `src/chem_extra.rs` 或 `src/content_shell.rs`。

停用物品时只写这里的 `retired`，不用去 `tests/known_items.txt`、`known_recipes.txt` 里删行。
