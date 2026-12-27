# 钨的精炼与回收（machine:smart_tungsten）

共 22 个任务。本文件由任务数据生成，不要手改。

| 任务 | 标题 | 前置 | 完成条件 | 奖励 |
| --- | --- | --- | --- | --- |
| machine:w_feed | 碱浸备料 | machine:tungsten_concentrate | 持有 lye ×8；持有 tungsten_concentrate ×32 | lye ×2 |
| machine:w_liquor | 粗钨酸盐 | machine:w_feed | 持有 w_liquor ×8 | lye ×2 |
| machine:w_pure | 净钨酸盐 | machine:w_liquor | 交付 w_pure ×8 | lye ×2 |
| machine:w_apt | 仲钨酸铵 | machine:w_pure | 持有 w_apt ×8 | 经验 30 |
| machine:w_yellow | 焙烧黄钨 | machine:w_apt、machine:smart_foundry | 持有 w_yellow ×8 | powder_coal ×2 |
| machine:w_fine | 细粒钨粉 | machine:w_yellow | 持有 w_fine ×4 | plate_steel ×2 |
| machine:w_coarse | 粗粒钨粉 | machine:w_yellow | 持有 w_coarse ×4 | powder_coal ×2 |
| machine:w_fork | 还原炉分流 | machine:w_yellow | 放置 foundry_controller_t5 ×3；持有 w_yellow ×12 | powder_coal ×2 |
| machine:w_carbide | 碳化钨粒 | machine:w_coarse | 持有 w_carbide ×4 | plate_steel ×2 |
| machine:w_balance | 两炉合批 | machine:w_coarse、machine:w_fine | 持有 w_coarse ×8；持有 w_fine ×8 | plate_steel ×2 |
| machine:w_blend | 级配钨粉 | machine:w_balance | 持有 w_blend ×4 | plate_steel ×2 |
| machine:w_insert | 硬质刀片 | machine:w_carbide | 持有 w_insert ×4 | plate_steel ×2 |
| machine:w_green | 冷压钨坯 | machine:w_blend | 持有 w_green ×2 | 经验 30 |
| machine:w_spent | 废硬质合金 | machine:w_insert | 持有 w_spent ×4 | plate_steel ×2 |
| machine:w_sinter | 预烧钨条 | machine:w_green | 交付 w_sinter ×2 | 经验 30 |
| machine:w_scrub | 脱脂刀料 | machine:w_spent | 持有 w_scrub ×4 | plate_steel ×2 |
| machine:w_bar | 垂熔钨条 | machine:w_sinter | 持有 w_bar ×2 | 经验 30 |
| machine:w_reclaim | 再生钨氧粉 | machine:w_scrub | 持有 w_reclaim ×3 | 经验 30 |
| machine:w_swage | 旋锻线坯 | machine:w_bar | 交付 w_swage ×4 | wire ×2 |
| machine:w_carbide_loop | 旧刀回炉（可选） | machine:w_reclaim、machine:tungsten_reduction | 交付 w_reclaim ×6；交付 powder_tungsten ×4 | 经验 30 |
| machine:w_filament | 精拉钨丝 | machine:w_swage | 持有 w_filament ×16 | wire ×2 |
| machine:w_coils | 绕组供丝（可选） | machine:w_filament | 交付 w_filament ×32；交付 wire_tungsten ×16 | 经验 30 |
