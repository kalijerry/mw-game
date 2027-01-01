# 街区精修补丁

将待精修底图复制到独立的制作目录。退出游戏并确认写盘完成后，导出同一区域的底图方块与制作副本方块。导出只需方块材质，角色位置、背包、时间、模拟状态与无关区块应排除。留存原始底图与制作副本。

快照 JSON 包含 `version` 和 `blocks`。方块行格式为 `[x,y,z,材质]`，未列出的格子默认为空气。对比使用相同的导出范围，可用 `--bounds` 指定含端点的最小和最大 X、Y、Z。可选的 `objects` 每项包含当前版本的 `id` 和 `bounds`，并可附上经核验的 `persistent_id`、位移检测用的 `anchor` 和形状指纹 `geometry`。普通编号只在其版本内有效。

```sh
python -m tools.real_district.edits compare base.json manual.json --bounds -20 0 -20 20 20 20 > edits.json
python -m tools.real_district.edits preview edits.json newer.json > review.json
```

预览列出冲突格、旧底图值、人工值、新底图值和影响范围。检查后用 `--choices choices.json` 在原补丁上重新生成预览。每条选择包括 `cell` 和 `choice`，例如 `{"cell":[4,2,1],"choice":"upstream"}` 采用新底图，`"manual"` 保留人工值，`{"value":"brick","cell":[5,2,1]}` 在新位置重做。采用与新底图相同的值时会移除该处补丁操作。

发布前在新生成的独立暂存副本执行 `apply(world, patch)`。当前值与补丁预期不符，或补丁有未解冲突时会拒绝重放。撤销用同一版本补丁执行 `apply(world, patch, reverse=True)`。工具读取 JSON 快照并输出补丁，原始快照及玩家存档由调用方保留。
