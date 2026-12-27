# 智能时代（machine:smart）

共 12 个任务。本文件由任务数据生成，不要手改。

| 任务 | 标题 | 前置 | 完成条件 | 奖励 |
| --- | --- | --- | --- | --- |
| machine:smart_foundry | 五档铸造厂 |  | 放置 foundry_controller_t5 ×1 | 钨矿 ×16 |
| machine:tungsten_ore | 远域的钨 |  | 持有 钨矿 ×64 | powder_sulfur ×16 |
| machine:tungsten_concentrate | 钨精矿 | machine:tungsten_ore | 持有 tungsten_concentrate ×32 | powder_sulfur ×32 |
| machine:tungsten_oxide | 硫液浸出 | machine:tungsten_concentrate | 放置 chem_controller_t5 ×1；持有 tungsten_oxide ×32 | 钨矿 ×16 |
| machine:tungsten_reduction | 氢还原 | machine:smart_foundry、machine:tungsten_oxide | 持有 powder_tungsten ×32 | 钨矿 ×32 |
| machine:tungsten_sinter | 氮气烧结 | machine:tungsten_reduction | 持有 ingot_tungsten ×32 | 经验 20 |
| machine:tungsten_forming | 熔铸成形 | machine:tungsten_sinter | 持有 plate_tungsten ×16；持有 rod_tungsten ×8；持有 gear_tungsten ×4 | casing_t5 ×2 |
| machine:casing_t6 | 六档机壳 | machine:tungsten_forming | 持有 casing_t6 ×4 | circuit ×16 |
| machine:tungsten_bulk | 钨线扩产（可选） | machine:tungsten_forming | 交付 plate_tungsten ×256 | 经验 60 |
| machine:component_line_t6 | 六档组件线 | machine:casing_t6 | 放置 component_line_controller_t6 ×1 | control_board_t5 ×4 |
| machine:control_board_t6 | 六档控制板 | machine:component_line_t6 | 持有 control_board_t6 ×8 | rod_tungsten ×8 |
| machine:drive_t6 | 六档驱动件 | machine:component_line_t6 | 持有 drive_t6 ×8 | 经验 40 |
