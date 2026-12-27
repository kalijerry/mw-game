# 工厂：库网（light:fac_vault）

共 88 个任务。本文件由任务数据生成，不要手改。

| 任务 | 标题 | 前置 | 完成条件 | 奖励 |
| --- | --- | --- | --- | --- |
| light:vlt_resonite | 共振晶 |  | 持有 vault_resonite ×8 | 经验 5 |
| light:vlt_charger | 充能器 |  | 持有 vault_charger ×1 | 经验 5 |
| light:vlt_grinder | 晶磨机 | light:vlt_resonite | 持有 vault_grinder ×1 | 经验 8 |
| light:vlt_charged | 充能共振晶 | light:vlt_charger | 持有 vault_resonite_charged ×8 | 经验 8 |
| light:vlt_crank | 手摇曲柄（可选） | light:vlt_charger | 持有 vault_crank ×1 | 经验 8 |
| light:vlt_dust | 共振晶粉 | light:vlt_grinder | 持有 vault_resonite_dust ×8 | 经验 11 |
| light:vlt_stamper | 压印机 | light:vlt_charged | 持有 vault_stamper ×1 | 经验 11 |
| light:vlt_entropy | 充能工具（可选） | light:vlt_charged | 持有 vault_tool_entropy ×1；持有 vault_tool_staff ×1 | 经验 11 |
| light:vlt_growth | 晶体催生器 | light:vlt_dust | 持有 vault_growth_booster ×1 | 经验 14 |
| light:vlt_stamps | 四种压模 | light:vlt_stamper | 持有 vault_stamp_silicon ×1；持有 vault_stamp_path ×1；持有 vault_stamp_count ×1；持有 vault_stamp_orch ×1 | 经验 14 |
| light:vlt_silicon | 硅板 | light:vlt_stamper | 持有 vault_silicon ×16 | 经验 14 |
| light:vlt_prism | 彩晶 | light:vlt_growth | 持有 vault_prism_crystal ×8 | 经验 17 |
| light:vlt_path | 路径处理器 | light:vlt_stamps、light:vlt_silicon | 持有 vault_proc_path ×8 | 经验 17 |
| light:vlt_count | 计数处理器 | light:vlt_stamps、light:vlt_silicon | 持有 vault_proc_count ×8 | 经验 17 |
| light:vlt_orch | 编排处理器 | light:vlt_stamps、light:vlt_silicon | 持有 vault_proc_orch ×8 | 经验 17 |
| light:vlt_frame | 框架和外壳 | light:vlt_path | 持有 vault_frame ×4；持有 vault_cell_shell ×4 | 经验 20 |
| light:vlt_cores | 成型与拆解核心 | light:vlt_path | 持有 vault_core_form ×4；持有 vault_core_break ×4 | 经验 20 |
| light:vlt_hub | 枢纽核 | light:vlt_orch | 持有 vault_hub_core ×1 | 经验 20 |
| light:vlt_rack | 盘架 | light:vlt_count | 持有 vault_rack ×1 | 经验 20 |
| light:vlt_part1 | 1 级存储组件 | light:vlt_count | 持有 vault_part_cell_1 ×4 | 经验 20 |
| light:vlt_screen_part | 显示元件 | light:vlt_prism、light:vlt_frame | 持有 vault_cell_screen ×4 | 经验 23 |
| light:vlt_disk1 | 1 级存储盘 | light:vlt_rack、light:vlt_part1 | 持有 vault_disk_1 ×2 | 经验 23 |
| light:vlt_line | 轻线 | light:vlt_hub | 持有 vault_line_light ×16 | 经验 23 |
| light:vlt_shell | 处理机壳 | light:vlt_frame | 持有 vault_proc_shell ×4 | 经验 23 |
| light:vlt_disk2 | 2 级存储盘 | light:vlt_disk1 | 持有 vault_disk_2 ×1 | 经验 26 |
| light:vlt_tank1 | 一级流体盘 | light:vlt_disk1 | 持有 vault_part_tank_1 ×1；持有 vault_disk_fluid_1 ×1 | 经验 26 |
| light:vlt_bench | 元件工作台 | light:vlt_disk1 | 持有 vault_cell_bench ×1 | 经验 26 |
| light:vlt_term | 终端 | light:vlt_hub、light:vlt_screen_part | 持有 vault_term ×1 | 经验 26 |
| light:vlt_trunk | 干线 | light:vlt_line | 持有 vault_line_trunk ×16 | 经验 26 |
| light:vlt_wrench | 线路扳手（可选） | light:vlt_line | 持有 vault_tool_wrench ×1 | 经验 26 |
| light:vlt_probe | 网络检测仪（可选） | light:vlt_line | 持有 vault_tool_probe ×1 | 经验 26 |
| light:vlt_port_in | 导入口 | light:vlt_line、light:vlt_cores | 持有 vault_port_in ×1 | 经验 26 |
| light:vlt_buffer | 64 件暂存块 | light:vlt_shell | 持有 vault_proc_buffer_t1 ×2 | 经验 26 |
| light:vlt_core | 1 路处理核 | light:vlt_shell | 持有 vault_proc_core_t1 ×1 | 经验 26 |
| light:vlt_disk3 | 3 级存储盘 | light:vlt_disk2 | 持有 vault_disk_3 ×1 | 经验 29 |
| light:vlt_fluid2 | 2 级流体盘（可选） | light:vlt_tank1 | 持有 vault_disk_fluid_2 ×1 | 经验 29 |
| light:vlt_term_craft | 合成终端 | light:vlt_term | 持有 vault_term_craft ×1 | 经验 29 |
| light:vlt_term_fluid | 流体终端（可选） | light:vlt_term、light:vlt_tank1 | 持有 vault_term_fluid ×1 | 经验 29 |
| light:vlt_term_secure | 权限终端和身份卡（可选） | light:vlt_term | 持有 vault_term_secure ×1；持有 vault_pass_card ×1 | 经验 29 |
| light:vlt_gate | 隔离口（可选） | light:vlt_trunk | 持有 vault_port_gate ×1 | 经验 29 |
| light:vlt_memory | 记忆卡（可选） | light:vlt_probe | 持有 vault_tool_memory ×1 | 经验 29 |
| light:vlt_painter | 染色器和染色球（可选） | light:vlt_wrench | 持有 vault_tool_painter ×1；持有 vault_paint_ball ×8 | 经验 29 |
| light:vlt_port_out | 导出口 | light:vlt_port_in | 持有 vault_port_out ×1 | 经验 29 |
| light:vlt_port_ext | 外部存储接口 | light:vlt_port_in | 持有 vault_port_ext ×1 | 经验 29 |
| light:vlt_stock_screen | 库存屏（可选） | light:vlt_screen_part、light:vlt_term | 持有 vault_screen_stock ×1 | 经验 29 |
| light:vlt_buffer2 | 256 件暂存块（可选） | light:vlt_buffer | 持有 vault_proc_buffer_t2 ×1 | 经验 29 |
| light:vlt_core2 | 2 路处理核（可选） | light:vlt_core | 持有 vault_proc_core_t2 ×1 | 经验 29 |
| light:vlt_monitor | 任务监视块（可选） | light:vlt_core | 持有 vault_proc_monitor ×1 | 经验 29 |
| light:vlt_tunnel | 物品隧道端点（可选） | light:vlt_trunk、light:vlt_orch | 持有 vault_tunnel_item ×2 | 经验 29 |
| light:vlt_disk4 | 4 级存储盘（可选） | light:vlt_disk3 | 持有 vault_disk_4 ×1 | 经验 30 |
| light:vlt_fluid3 | 3 级流体盘（可选） | light:vlt_fluid2 | 持有 vault_disk_fluid_3 ×1 | 经验 30 |
| light:vlt_fluid_ports | 流体端口（可选） | light:vlt_port_out、light:vlt_tank1 | 持有 vault_port_in_fluid ×1；持有 vault_port_out_fluid ×1；持有 vault_port_ext_fluid ×1 | 经验 30 |
| light:vlt_card_basic | 基础卡和高级卡 | light:vlt_port_out | 持有 vault_card_basic ×4；持有 vault_card_adv ×4 | 经验 30 |
| light:vlt_restock | 补货接口（可选） | light:vlt_port_out | 持有 vault_port_restock ×1 | 经验 30 |
| light:vlt_swap_screen | 兑换屏（可选） | light:vlt_stock_screen | 持有 vault_screen_swap ×1 | 经验 30 |
| light:vlt_blank | 空白工艺卡 | light:vlt_term_craft | 持有 vault_rcard_blank ×8 | 经验 30 |
| light:vlt_buffer3 | 1024 件暂存块（可选） | light:vlt_buffer2 | 持有 vault_proc_buffer_t3 ×1 | 经验 30 |
| light:vlt_core3 | 4 路处理核（可选） | light:vlt_core2 | 持有 vault_proc_core_t3 ×1 | 经验 30 |
| light:vlt_tunnel_more | 其他隧道（可选） | light:vlt_tunnel | 持有 vault_tunnel_fluid ×1；持有 vault_tunnel_power ×1；持有 vault_tunnel_signal ×1 | 经验 30 |
| light:vlt_tunnel_channel | 通道隧道和名册（可选） | light:vlt_tunnel | 持有 vault_tunnel_channel ×2；持有 vault_term_roster ×1 | 经验 30 |
| light:vlt_wireless | 无线接入和随身终端（可选） | light:vlt_term_craft | 持有 vault_wireless_point ×1；持有 vault_tool_pocket ×1 | 经验 30 |
| light:vlt_bulk | 单品巨库（可选） | light:vlt_disk3 | 持有 vault_bulk_core ×1；持有 vault_bulk_cell ×4 | 经验 30 |
| light:vlt_spatial | 区域封存（可选） | light:vlt_disk3 | 持有 vault_spatial_io ×1；持有 vault_spatial_pylon ×4 | 经验 30 |
| light:vlt_condenser | 聚合器和弹丸（可选） | light:vlt_port_out | 持有 vault_condenser ×1；持有 vault_matter_ball ×16 | 经验 30 |
| light:vlt_disk5 | 5 级存储盘（可选） | light:vlt_disk4 | 持有 vault_disk_5 ×1 | 经验 30 |
| light:vlt_fluid4 | 4 级流体盘（可选） | light:vlt_fluid3 | 持有 vault_disk_fluid_4 ×1 | 经验 30 |
| light:vlt_card_speed | 加速卡 | light:vlt_card_basic | 持有 vault_card_speed ×4 | 经验 30 |
| light:vlt_card_cap | 容量卡 | light:vlt_card_basic | 持有 vault_card_cap ×2 | 经验 30 |
| light:vlt_card_filter | 模糊卡和反相卡（可选） | light:vlt_card_basic | 持有 vault_card_fuzzy ×1；持有 vault_card_invert ×1 | 经验 30 |
| light:vlt_card_signal | 信号卡（可选） | light:vlt_card_basic | 持有 vault_card_signal ×1 | 经验 30 |
| light:vlt_term_card | 工艺卡编码终端 | light:vlt_blank | 持有 vault_term_card ×1 | 经验 30 |
| light:vlt_buffer4 | 4096 件暂存块（可选） | light:vlt_buffer3 | 持有 vault_proc_buffer_t4 ×1 | 经验 30 |
| light:vlt_core4 | 8 路处理核（可选） | light:vlt_core3 | 持有 vault_proc_core_t4 ×1 | 经验 30 |
| light:vlt_range | 增程件（可选） | light:vlt_wireless | 持有 vault_card_range ×1 | 经验 30 |
| light:vlt_pocket | 便携盘（可选） | light:vlt_wireless | 持有 vault_pocket_disk 或 vault_pocket_disk_fluid ×1 | 经验 30 |
| light:vlt_bulk_fluid | 单液巨库控制器（可选） | light:vlt_bulk | 持有 vault_bulk_core_fluid ×1 | 经验 30 |
| light:vlt_spatial_disk | 4³ 封存盘（可选） | light:vlt_spatial | 持有 vault_disk_region_1 ×1 | 经验 30 |
| light:vlt_cannon | 压缩炮（可选） | light:vlt_condenser | 持有 vault_tool_cannon ×1 | 经验 30 |
| light:vlt_disk6 | 6 级存储盘（可选） | light:vlt_disk5 | 持有 vault_disk_6 ×1 | 经验 30 |
| light:vlt_fluid5 | 5 级流体盘（可选） | light:vlt_fluid4 | 持有 vault_disk_fluid_5 ×1 | 经验 30 |
| light:vlt_sig_port | 库存信号口（可选） | light:vlt_card_signal | 持有 vault_port_signal ×1 | 经验 30 |
| light:vlt_card_asm | 装配工艺卡 | light:vlt_term_card | 持有 vault_rcard_asm ×4 | 经验 30 |
| light:vlt_card_proc | 加工工艺卡 | light:vlt_term_card | 持有 vault_rcard_proc ×4 | 经验 30 |
| light:vlt_disk7 | 7 级存储盘（可选） | light:vlt_disk6 | 持有 vault_disk_7 ×1 | 经验 30 |
| light:vlt_toggle | 开关信号口（可选） | light:vlt_sig_port | 持有 vault_port_toggle 或 vault_port_toggle_inv ×1 | 经验 30 |
| light:vlt_lux | 亮度探测器（可选） | light:vlt_sig_port | 持有 vault_sensor_lux ×1 | 经验 30 |
| light:vlt_maker | 自动装配台 | light:vlt_card_asm | 持有 vault_assembler ×1 | 经验 30 |
| light:vlt_feed | 供料口和供料终端 | light:vlt_maker | 持有 vault_port_feed ×1；持有 vault_term_feed ×1 | 经验 30 |
