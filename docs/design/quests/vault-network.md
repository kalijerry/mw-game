# 库网（vault:network）

共 40 个任务。本文件由任务数据生成，不要手改。

| 任务 | 标题 | 前置 | 完成条件 | 奖励 |
| --- | --- | --- | --- | --- |
| vault:network_grinder | 晶磨机 |  | 放置 vault_grinder ×1 | 经验 10；vault_resonite_dust ×2 |
| vault:network_charger | 充能器 |  | 放置 vault_charger ×1 | 经验 10；wire ×4 |
| vault:network_stamper | 压印机 |  | 放置 vault_stamper ×1 | 经验 10；铜锭 ×8 |
| vault:network_booster | 晶体催生器 |  | 放置 vault_growth_booster ×1 | 经验 10；细沙 ×16 |
| vault:network_hub | 枢纽核 |  | 放置 vault_hub_core ×1 | 经验 10；wire ×8 |
| vault:network_dust | 共振晶粉 | vault:network_grinder | 持有 vault_resonite_dust ×1 | 经验 10；玻璃 ×4 |
| vault:network_charged | 充能共振晶 | vault:network_charger | 持有 vault_resonite_charged ×1 | 经验 10；铁锭 ×4 |
| vault:network_silicon | 硅板 | vault:network_stamper | 持有 vault_silicon ×1 | 经验 10；wire ×6 |
| vault:network_prism | 彩晶 | vault:network_dust、vault:network_booster | 持有 vault_prism_crystal ×1 | 经验 10 |
| vault:network_light | 轻线 | vault:network_hub | 合成 vault_line_light ×1 | 经验 10；植物纤维 ×4 |
| vault:network_wrench | 线路扳手 | vault:network_light | 合成 vault_tool_wrench ×1 | 经验 10 |
| vault:network_path | 路径处理器 | vault:network_silicon | 持有 vault_proc_path ×1 | 经验 10；wire ×6 |
| vault:network_count | 计数处理器 | vault:network_silicon、vault:network_charged | 持有 vault_proc_count ×1 | 经验 10；vault_resonite ×4 |
| vault:network_orch | 编排处理器 | vault:network_silicon、vault:network_charged | 持有 vault_proc_orch ×1 | 经验 10；vault_resonite_charged ×2 |
| vault:network_trunk | 干线 | vault:network_light | 合成 vault_line_trunk ×1 | 经验 10 |
| vault:network_probe | 网络检测仪 | vault:network_charged | 合成 vault_tool_probe ×1 | 经验 10 |
| vault:network_disk1 | 第一张存储盘 | vault:network_path、vault:network_dust | 合成 vault_disk_1 ×1 | 经验 10；玻璃 ×4 |
| vault:network_disk4 | 扩盘 | vault:network_disk1、vault:network_orch | 合成 vault_disk_4 ×1 | 经验 10 |
| vault:network_fluid_disk | 流体盘 | vault:network_path | 合成 vault_disk_fluid_1 ×1 | 经验 10；玻璃 ×4 |
| vault:network_rack | 盘架 | vault:network_disk1、vault:network_hub | 放置 vault_rack ×1 | 经验 10；玻璃 ×4 |
| vault:network_painter | 染色器 | vault:network_path | 合成 vault_tool_painter ×1 | 经验 10 |
| vault:network_partition | 专用盘 | vault:network_disk1 | 确认 | 经验 10；vault_disk_1 ×1 |
| vault:network_fluid_term | 流体终端 | vault:network_fluid_disk、vault:network_term | 放置 vault_term_fluid ×1 | 经验 10 |
| vault:network_proc1 | 处理核 | vault:network_path、vault:network_hub | 放置 vault_proc_core_t1 ×1 | 经验 10；铁锭 ×8 |
| vault:network_term | 终端 | vault:network_rack、vault:network_light | 放置 vault_term ×1 | 经验 10；vault_line_light ×8 |
| vault:network_port_in | 导入口 | vault:network_rack | 放置 vault_port_in ×1 | 经验 10；vault_line_light ×8 |
| vault:network_fluid_ports | 流体导入口 | vault:network_fluid_disk、vault:network_port_in | 放置 vault_port_in_fluid ×1 | 经验 10 |
| vault:network_priority | 溢出盘 | vault:network_partition | 确认 | 经验 10；vault_disk_1 ×1 |
| vault:network_proc8 | 八路处理核 | vault:network_proc1、vault:network_orch | 合成 vault_proc_core_t4 ×1 | 经验 10 |
| vault:network_craft_term | 合成终端 | vault:network_term、vault:network_count | 放置 vault_term_craft ×1 | 经验 10；vault_line_light ×8 |
| vault:network_port_out | 导出口 | vault:network_rack | 放置 vault_port_out ×1 | 经验 10；vault_line_light ×8 |
| vault:network_external | 外部存储接口 | vault:network_port_in、vault:network_port_out | 放置 vault_port_ext ×1 | 经验 10 |
| vault:network_wireless | 无线接入点 | vault:network_term、vault:network_charged | 放置 vault_wireless_point ×1 | 经验 10；铁锭 ×4 |
| vault:network_signal | 库存信号口 | vault:network_term | 放置 vault_port_signal ×1 | 经验 10 |
| vault:network_gate | 隔离口 | vault:network_trunk、vault:network_orch | 放置 vault_port_gate ×1 | 经验 10 |
| vault:network_bulk_cell | 高级存储组件 | vault:network_disk4 | 合成 vault_part_cell_5 ×1 | 经验 10 |
| vault:network_region | 区域封存口（可选） | vault:network_orch、vault:network_count、vault:network_prism | 合成 vault_spatial_io ×1 | 经验 10 |
| vault:network_pocket | 随身终端 | vault:network_wireless、vault:network_count | 合成 vault_tool_pocket ×1 | 经验 10 |
| vault:network_bulk | 单品巨库 | vault:network_bulk_cell、vault:network_orch | 放置 vault_bulk_core ×1 | 经验 10 |
| vault:network_bulk_fluid | 单液巨库（可选） | vault:network_bulk、vault:network_fluid_disk | 放置 vault_bulk_core_fluid ×1 | 经验 10 |
