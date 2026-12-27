# 工厂：库网（light:fac_vault）

共 78 个任务。本文件由任务数据生成，不要手改。

| 任务 | 标题 | 前置 | 完成条件 | 奖励 |
| --- | --- | --- | --- | --- |
| light:vlt_grinder | 晶磨机 |  | 持有 vault_grinder ×1 | 铁锭 ×4 |
| light:vlt_line | 入库线路 |  | 放置 vault_line_light ×16；放置 vault_port_in ×1 | vault_silicon ×4 |
| light:vlt_server_room | 算力机房（可选） | light:vlt_core_up | 放置 server_room_controller_t2 或 server_room_controller_t3 或 server_room_controller_t4 或 server_room_controller_t5 ×1；放置 rack_cabinet ×2 | circuit ×4 |
| light:vlt_dust | 共振晶粉 | light:vlt_grinder | 持有 vault_resonite_dust ×16 | 齿轮 ×4 |
| light:vlt_trunk | 干线 | light:vlt_line | 持有 vault_line_trunk ×16 | 经验 8 |
| light:vlt_wrench | 线路扳手 | light:vlt_line | 持有 vault_tool_wrench ×1 | circuit ×4 |
| light:vlt_cores | 成型与拆解核心 | light:vlt_line | 持有 vault_core_form ×8；持有 vault_core_break ×8 | iron_tube ×4 |
| light:vlt_growth | 晶体农场 | light:vlt_dust | 放置 vault_growth_booster ×1；放置 vault_grinder ×1 | vault_resonite ×4 |
| light:vlt_crank | 手摇曲柄（可选） | light:vlt_dust | 持有 vault_crank ×1 | 铁锭 ×4 |
| light:vlt_gate | 隔离口（可选） | light:vlt_trunk | 持有 vault_port_gate ×1 | 经验 11 |
| light:vlt_probe | 网络检测仪 | light:vlt_wrench | 持有 vault_tool_probe ×1 | circuit ×4 |
| light:vlt_painter | 染色器和染色球（可选） | light:vlt_wrench | 持有 vault_tool_painter ×1；持有 vault_paint_ball ×8 | vault_resonite_dust ×4 |
| light:vlt_parts | 盘心和外壳 | light:vlt_dust | 持有 vault_part_cell_1 ×4；持有 vault_cell_shell ×4 | vault_resonite_dust ×4 |
| light:vlt_port_out | 出库喂料 | light:vlt_cores | 放置 vault_port_out ×2；放置 漏斗 ×2 | wire ×4 |
| light:vlt_port_ext | 外部存储接口 | light:vlt_cores | 持有 vault_port_ext ×1 | 经验 11 |
| light:vlt_tunnel | 物品隧道端点（可选） | light:vlt_trunk | 持有 vault_tunnel_item ×2 | 齿轮 ×4 |
| light:vlt_stock | 共振晶备货 | light:vlt_growth | 持有 vault_resonite ×32；持有 vault_resonite_charged ×16 | 经验 14 |
| light:vlt_prism | 彩晶 | light:vlt_growth | 持有 vault_prism_crystal ×8 | 经验 14 |
| light:vlt_memory | 记忆卡（可选） | light:vlt_probe | 持有 vault_tool_memory ×1 | 经验 14 |
| light:vlt_disks | 六张一级盘 | light:vlt_parts | 持有 vault_disk_1 ×6 | 铁锭 ×4 |
| light:vlt_tank | 一级流体盘 | light:vlt_parts | 持有 vault_part_tank_1 ×1；持有 vault_disk_fluid_1 ×1 | iron_plate ×4 |
| light:vlt_auto_line | 自循环矿线 | light:vlt_port_out | 放置 vault_port_out ×1；放置 crusher ×1；放置 熔炉 ×1；放置 vault_port_in ×1 | 齿轮 ×4 |
| light:vlt_cards | 基础卡和高级卡 | light:vlt_port_out | 持有 vault_card_basic ×8；持有 vault_card_adv ×8 | wire ×4 |
| light:vlt_channel | 通道隧道和名册（可选） | light:vlt_tunnel | 持有 vault_tunnel_channel ×2；持有 vault_term_roster ×1 | 经验 14 |
| light:vlt_supply_dust | 供应共振晶 | light:vlt_growth | 交付 vault_resonite ×32 | vault_silicon ×16 |
| light:vlt_tunnel_power | 能量隧道端点（可选） | light:vlt_tunnel | 持有 vault_tunnel_power ×2 | 经验 14 |
| light:vlt_tunnel_signal | 信号隧道端点（可选） | light:vlt_tunnel | 持有 vault_tunnel_signal ×2 | wire ×4 |
| light:vlt_tunnel_light | 光隧道端点（可选） | light:vlt_tunnel | 持有 vault_tunnel_light ×2 | 经验 14 |
| light:vlt_bench | 元件工作台 | light:vlt_disks | 持有 vault_cell_bench ×1 | 经验 17 |
| light:vlt_disk2 | 二三级存储盘 | light:vlt_disks | 持有 vault_disk_2 或 vault_disk_3 ×1 | 铁锭 ×4 |
| light:vlt_tank_big | 大流体盘（可选） | light:vlt_tank | 持有 vault_disk_fluid_2 或 vault_disk_fluid_3 或 vault_disk_fluid_4 或 vault_disk_fluid_5 ×1 | 经验 17 |
| light:vlt_term | 分处取料点 | light:vlt_disks | 放置 vault_term ×1；放置 vault_rack ×1；放置 vault_disk_1 ×2 | vault_silicon ×4 |
| light:vlt_auto_stock | 闭环产出 | light:vlt_auto_line | 交付 铁锭 ×256；交付 铜锭 ×128 | vault_resonite_dust ×4 |
| light:vlt_speed | 加速卡 | light:vlt_cards | 持有 vault_card_speed ×8 | 齿轮 ×4 |
| light:vlt_cap | 容量卡 | light:vlt_cards | 持有 vault_card_cap ×4 | vault_resonite_dust ×4 |
| light:vlt_sig_port | 信号卡和库存信号口（可选） | light:vlt_cards | 持有 vault_card_signal ×1；持有 vault_port_signal ×1 | vault_resonite ×4 |
| light:vlt_entropy | 充能工具（可选） | light:vlt_stock | 持有 vault_tool_entropy ×1；持有 vault_tool_staff ×1 | 经验 17 |
| light:vlt_tunnel_fluid | 流体隧道端点（可选） | light:vlt_tunnel、light:vlt_tank | 持有 vault_tunnel_fluid ×2 | 经验 17 |
| light:vlt_fuzzy | 模糊卡（可选） | light:vlt_cards | 持有 vault_card_fuzzy ×1 | 经验 17 |
| light:vlt_invert | 反相卡（可选） | light:vlt_cards | 持有 vault_card_invert ×1 | 经验 17 |
| light:vlt_fluid_in | 流体入库（可选） | light:vlt_tank、light:vlt_cores | 放置 vault_port_in_fluid ×1；放置 water_pump_t1 ×1 | iron_tube ×4 |
| light:vlt_remote_line | 远端矿点入库 | light:vlt_tunnel、light:vlt_auto_line | 放置 vault_tunnel_item ×1；放置 vault_port_in ×1；放置 crusher ×1 | 齿轮 ×4 |
| light:vlt_disk_big | 大容量盘（可选） | light:vlt_disk2 | 持有 vault_disk_4 或 vault_disk_5 或 vault_disk_6 或 vault_disk_7 ×1 | 经验 20 |
| light:vlt_term_fluid | 流体终端（可选） | light:vlt_term、light:vlt_tank | 持有 vault_term_fluid ×1 | 经验 20 |
| light:vlt_term_secure | 权限终端和身份卡（可选） | light:vlt_term | 持有 vault_term_secure ×1；持有 vault_pass_card ×1 | vault_silicon ×4 |
| light:vlt_restock | 补货接口 | light:vlt_speed、light:vlt_cap | 持有 vault_port_restock ×1 | 铜锭 ×4 |
| light:vlt_toggle | 开关信号口（可选） | light:vlt_sig_port | 持有 vault_port_toggle 或 vault_port_toggle_inv ×1 | vault_resonite ×4 |
| light:vlt_lux | 亮度探测器（可选） | light:vlt_sig_port | 持有 vault_sensor_lux ×1 | 经验 20 |
| light:vlt_stock_screen | 库存屏墙 | light:vlt_term | 放置 vault_screen_stock ×4 | 经验 20 |
| light:vlt_blank | 空白工艺卡 | light:vlt_term | 持有 vault_rcard_blank ×32 | vault_resonite_dust ×4 |
| light:vlt_wireless | 无线接入和随身终端 | light:vlt_term | 放置 vault_wireless_point ×1；持有 vault_tool_pocket ×1 | 经验 20 |
| light:vlt_bulk | 单品巨库（可选） | light:vlt_disk2、light:vlt_auto_stock | 放置 vault_bulk_core ×1；放置 vault_bulk_cell ×8 | 铁锭 ×4 |
| light:vlt_spatial | 区域封存（可选） | light:vlt_prism、light:vlt_disk2 | 持有 vault_spatial_io ×1；持有 vault_spatial_pylon ×4 | 经验 20 |
| light:vlt_condenser | 聚合器和弹丸（可选） | light:vlt_auto_stock | 持有 vault_condenser ×1；持有 vault_matter_ball ×16 | 铁锭 ×4 |
| light:vlt_supply_ingot | 供应铁锭 | light:vlt_auto_stock | 交付 铁锭 ×128 | vault_resonite ×16 |
| light:vlt_fluid_out | 流体出库（可选） | light:vlt_fluid_in | 放置 vault_port_out_fluid ×1；放置 tank ×1 | 经验 20 |
| light:vlt_fluid_ext | 外接储罐（可选） | light:vlt_fluid_in | 放置 vault_port_ext_fluid ×1；放置 tank ×1 | 经验 20 |
| light:vlt_swap_screen | 兑换屏（可选） | light:vlt_stock_screen | 持有 vault_screen_swap ×1 | 经验 23 |
| light:vlt_card_asm | 装配工艺卡 | light:vlt_blank | 持有 vault_rcard_asm ×8 | vault_silicon ×4 |
| light:vlt_card_proc | 加工工艺卡 | light:vlt_blank | 持有 vault_rcard_proc ×8 | iron_plate ×4 |
| light:vlt_shell | 处理机壳 | light:vlt_blank | 持有 vault_proc_shell ×8 | 铁锭 ×4 |
| light:vlt_range | 增程件（可选） | light:vlt_wireless | 持有 vault_card_range ×1 | 经验 23 |
| light:vlt_pocket | 便携盘（可选） | light:vlt_wireless | 持有 vault_pocket_disk 或 vault_pocket_disk_fluid ×1 | 经验 23 |
| light:vlt_bulk_fluid | 单液巨库控制器（可选） | light:vlt_bulk | 持有 vault_bulk_core_fluid ×1 | 经验 23 |
| light:vlt_spatial_disk | 4³ 封存盘（可选） | light:vlt_spatial | 持有 vault_disk_region_1 ×1 | 经验 23 |
| light:vlt_cannon | 压缩炮（可选） | light:vlt_condenser | 持有 vault_tool_cannon ×1 | 铁锭 ×4 |
| light:vlt_order_cell | 装配单元 | light:vlt_card_asm、light:vlt_port_out | 放置 vault_assembler ×2；放置 vault_term_craft ×1 | wire ×4 |
| light:vlt_proc_cell | 加工单元 | light:vlt_card_proc、light:vlt_port_out | 放置 vault_port_feed ×2；放置 press ×1；放置 former_t1 ×1 | 齿轮 ×4 |
| light:vlt_buffer | 64 件暂存块 | light:vlt_shell | 持有 vault_proc_buffer_t1 ×4 | 经验 26 |
| light:vlt_core | 1 路处理核 | light:vlt_shell | 放置 vault_proc_core_t1 ×3 | 经验 26 |
| light:vlt_order_gears | 大批下单 | light:vlt_order_cell、light:vlt_proc_cell | 持有 齿轮 ×128；持有 circuit ×64 | wire ×4 |
| light:vlt_buffer_up | 高档暂存块（可选） | light:vlt_buffer | 持有 vault_proc_buffer_t2 或 vault_proc_buffer_t3 或 vault_proc_buffer_t4 ×1 | 经验 29 |
| light:vlt_core_up | 高档处理核（可选） | light:vlt_core | 持有 vault_proc_core_t2 或 vault_proc_core_t3 或 vault_proc_core_t4 ×1 | 经验 29 |
| light:vlt_auto_plate | 线杆下单位 | light:vlt_order_cell、light:vlt_proc_cell | 放置 vault_port_feed ×1；放置 wire_drawer_t1 ×1；放置 lathe_t1 ×1 | 铜锭 ×4 |
| light:vlt_order_parts | 部件订单 | light:vlt_order_gears | 持有 casing_t1 ×32；持有 drive_t1 ×16 | iron_rod ×4 |
| light:vlt_monitor | 任务监视块 | light:vlt_core、light:vlt_order_gears | 持有 vault_proc_monitor ×1 | 经验 30 |
| light:vlt_auto_stock_parts | 常备件存量 | light:vlt_auto_plate、light:vlt_restock | 持有 wire ×256；持有 iron_rod ×128；持有 iron_plate ×256 | 铜锭 ×4 |
| light:vlt_auto_casing | 连做十六张订单（可选） | light:vlt_order_parts | vault:order_done ×16 | iron_rod ×4 |
