# 街道设施

`generate(world, data, entrances)` 应在地面、道路和建筑生成后运行。
它读取 `furniture` 和 `vegetation` 中的来源标识、种类、位置和可选朝向。
同一标识在多个数据片出现时只处理一次。输入朝向支持北为 0 的顺时针
角度和 `n/e/s/w`，缺值时面向最近车行道，并记录朝向为推定。

灯柱、信号设施、护栏、长椅、矮柱、乔木和灌木采用对应的体素组合。
道路灯使用现有 `light` 材质。横道、车道和入口保留低空通行空间；
护栏依附临车道的人行缘，树冠避开建筑轮廓和已有方块。遇到冲突时
按距离最多试移 3 格，检查周围能否继续步行绕过设施。

中心 40 米范围无来源设施时，允许在横道附近的步行面推定至多四盏灯，
每个象限一盏。记录标识以 `inferred:crossing_lamp:` 开头，来源为
`derived_crossing`。提供 `removed_furniture` 可按标识抑制生成，包括
精修手工移除的来源设施与推定设施。

返回的 `placed` 留存标识、原坐标、落点、方向与来源，
`adjusted` 和 `skipped` 包含冲突原因，`unknown` 保留待核对原记录。
跨片验收将相交数据片的点位汇入同一批次，重放时可随机打乱输入顺序。

复验命令为 `python3 -B -m unittest discover -s tools/real_district/furniture/tests`。
