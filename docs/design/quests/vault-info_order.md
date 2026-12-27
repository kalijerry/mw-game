# 库网下单与算力（vault:info_order）

共 16 个任务。本文件由任务数据生成，不要手改。

| 任务 | 标题 | 前置 | 完成条件 | 奖励 |
| --- | --- | --- | --- | --- |
| vault:o_assembler | 自动装配台 |  | 放置 vault_assembler ×1 | ic_g2 ×4 |
| vault:o_card_term | 编码终端 |  | 持有 vault_term_card ×1；持有 vault_rcard_blank ×8 | vault_silicon ×4 |
| vault:o_asm_cards | 装配工艺卡 | vault:o_assembler、vault:o_card_term | 持有 vault_rcard_asm ×4 | vault_rcard_blank ×4 |
| vault:o_feed | 供料口 | vault:o_card_term | 放置 vault_port_feed ×1 | vault_silicon ×4 |
| vault:o_proc_cards | 加工工艺卡 | vault:o_feed | 持有 vault_rcard_proc ×4 | vault_rcard_blank ×4 |
| vault:o_tunnel | 隧道到厂区 | vault:o_feed | 放置 vault_tunnel_item ×2；放置 vault_tunnel_power ×2 | vault_silicon ×8 |
| vault:o_first | 第一单 | vault:o_asm_cards、vault:o_proc_cards | vault:order_done ×1 | vault_rcard_blank ×8 |
| vault:o_buffer | 暂存块 | vault:o_first | 放置 vault_proc_buffer_t1 ×4 | vault_silicon ×8 |
| vault:o_parallel | 并行处理核 | vault:o_first | 放置 vault_proc_core_t2 或 vault_proc_core_t3 ×1 | vault_silicon ×8 |
| vault:o_monitor | 任务监视 | vault:o_first | 放置 vault_proc_monitor ×1 | vault_silicon ×4 |
| vault:o_stock_screen | 库存屏（可选） | vault:o_first | 放置 vault_screen_stock ×4 | vault_silicon ×4 |
| vault:o_restock | 补货接口 | vault:o_first | 放置 vault_port_restock ×1 | vault_silicon ×8 |
| vault:o_secure | 权限（可选） | vault:o_first | 放置 vault_term_secure ×1；持有 vault_pass_card ×1 | vault_silicon ×4 |
| vault:o_buffer_up | 高档暂存 | vault:o_buffer | 放置 vault_proc_buffer_t3 或 vault_proc_buffer_t4 ×1 | vault_silicon ×8 |
| vault:o_speed | 加速卡（可选） | vault:o_restock | 持有 vault_card_speed ×4 | vault_silicon ×4 |
| vault:o_server | 机房 | vault:o_parallel | 放置 server_room_controller_t5 ×1；放置 compute_rack ×4 | plate_titanium ×16 |
