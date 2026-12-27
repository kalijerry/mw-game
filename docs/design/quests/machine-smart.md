# 智能时代（machine:smart）

共 9 个任务。本文件由任务数据生成，不要手改。

| 任务 | 标题 | 前置 | 完成条件 | 奖励 |
| --- | --- | --- | --- | --- |
| machine:smart_foundry | 五档铸造厂 |  | 持有 foundry_controller_t5 ×1 | 经验 20 |
| machine:tungsten_ore | 远域的钨 |  | 持有 钨矿 ×64 | 经验 20 |
| machine:tungsten_concentrate | 钨精矿 | machine:tungsten_ore | 持有 tungsten_concentrate ×32 | 经验 20 |
| machine:tungsten_oxide | 硫液浸出 | machine:tungsten_concentrate | 持有 tungsten_oxide ×32 | 经验 20 |
| machine:tungsten_reduction | 氢还原 | machine:smart_foundry、machine:tungsten_oxide | 持有 powder_tungsten ×32 | 经验 20 |
| machine:tungsten_sinter | 氮气烧结 | machine:tungsten_reduction | 持有 ingot_tungsten ×32 | 经验 20 |
| machine:tungsten_forming | 熔铸成形 | machine:tungsten_sinter | 持有 plate_tungsten ×16；持有 rod_tungsten ×8；持有 gear_tungsten ×4 | 经验 20 |
| machine:casing_t6 | 六档机壳 | machine:tungsten_forming | 持有 casing_t6 ×4 | 经验 40 |
| machine:tungsten_bulk | 钨线扩产（可选） | machine:tungsten_forming | 持有 plate_tungsten ×256 | 经验 60 |
