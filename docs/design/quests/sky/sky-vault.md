# 库网到第一次自动下单（sky:vault）

共 38 个任务。本文件由任务数据生成，不要手改。

| 任务 | 标题 | 前置 | 完成条件 | 奖励 |
| --- | --- | --- | --- | --- |
| sky:resonite | 筛出共振晶 | sky:auto_screen | 持有 vault_resonite ×12 | 砾石 ×64 |
| sky:circuit | 电路 | sky:auto_screen | 持有 circuit ×4 | 经验 15 |
| sky:sand | 成堆的沙子 | sky:auto_screen | 持有 细沙 ×32 | 碎石 ×64 |
| sky:grinder | 晶磨机 | sky:resonite | 持有 vault_grinder ×1 | vault_resonite ×4 |
| sky:charged | 充能共振晶 | sky:resonite | 持有 vault_resonite_charged ×8 | vault_resonite_charged ×1 |
| sky:assembler | 组装机 | sky:circuit | 持有 assembler ×1 | 齿轮 ×4 |
| sky:silicon | 硅板 | sky:sand | 持有 vault_silicon ×8 | vault_silicon ×2 |
| sky:dust | 共振晶粉 | sky:grinder | 持有 vault_resonite_dust ×16 | 经验 20 |
| sky:charger | 充能器（可选） | sky:charged | 持有 vault_charger ×1 | 经验 15 |
| sky:stamper | 压印机 | sky:circuit、sky:resonite | 持有 vault_stamper ×1 | 经验 20 |
| sky:growth | 晶体农场 | sky:dust | 放置 vault_growth_booster ×1；放置 vault_grinder ×1 | vault_resonite ×4 |
| sky:processors | 三种处理器 | sky:stamper、sky:silicon、sky:charged | 持有 vault_proc_path ×2；持有 vault_proc_count ×2；持有 vault_proc_orch ×1 | vault_silicon ×4 |
| sky:prism | 彩晶（可选） | sky:growth | 持有 vault_prism_crystal ×8 | 经验 14 |
| sky:hub | 枢纽核 | sky:processors | 持有 vault_hub_core ×1 | 经验 20 |
| sky:rack | 机柜和存储盘 | sky:processors | 持有 vault_rack ×1；持有 vault_disk_1 ×1 | vault_line_light ×8 |
| sky:terminal | 合成终端 | sky:hub、sky:rack | 持有 vault_term_craft ×1 | 经验 30 |
| sky:ports | 进出口（可选） | sky:rack | 持有 vault_port_in 或 vault_port_out 或 vault_port_ext ×1 | 经验 15 |
| sky:disks | 六张一级盘 | sky:terminal | 持有 vault_disk_1 ×6 | vault_resonite ×8 |
| sky:card_term | 编码终端 | sky:terminal | 持有 vault_term_card ×1；持有 vault_rcard_blank ×4 | vault_rcard_blank ×4 |
| sky:line | 入库线路 | sky:terminal | 放置 vault_line_light ×16；放置 vault_port_in ×1 | vault_silicon ×4 |
| sky:disk2 | 二三级存储盘（可选） | sky:disks | 持有 vault_disk_2 或 vault_disk_3 ×1 | vault_part_cell_1 ×2 |
| sky:blank | 空白工艺卡 | sky:card_term | 持有 vault_rcard_blank ×32 | vault_resonite_dust ×4 |
| sky:cores | 成型与拆解核心 | sky:line | 持有 vault_core_form ×8；持有 vault_core_break ×8 | vault_resonite ×4 |
| sky:wrench | 线路扳手 | sky:line | 持有 vault_tool_wrench ×1 | wire ×16 |
| sky:trunk | 干线（可选） | sky:line | 持有 vault_line_trunk ×16 | wire ×32 |
| sky:brain | 处理核（可选） | sky:terminal | 持有 vault_proc_core_t1 ×1 | 经验 20 |
| sky:feed | 供料口 | sky:terminal | 持有 vault_port_feed ×1 | 经验 20 |
| sky:maker | 自动装配台 | sky:terminal、sky:assembler | 持有 vault_assembler ×1 | 经验 20 |
| sky:card_asm | 装配工艺卡 | sky:blank | 持有 vault_rcard_asm ×8 | vault_rcard_blank ×8 |
| sky:port_out | 出库喂料 | sky:cores、sky:ports | 放置 vault_port_out ×2；放置 漏斗 ×2 | wire ×4 |
| sky:feed_term | 供料终端 | sky:feed、sky:maker | 持有 vault_term_feed ×1 | 经验 20 |
| sky:sift_line | 筛料自动入库 | sky:port_out | 放置 sieve_t2 ×1；放置 漏斗 ×2；放置 vault_port_in ×1 | 砾石 ×128 |
| sky:cards | 基础卡和高级卡（可选） | sky:port_out | 持有 vault_card_basic ×8；持有 vault_card_adv ×8 | iron_plate ×16 |
| sky:first_order | 第一次自动下单 | sky:card_asm、sky:maker、sky:feed、sky:feed_term | vault:order_done ×1 | vault_disk_1 ×2；经验 60 |
| sky:sift_stock | 筛矿备料 | sky:sift_line | 交付 铁锭 ×64；交付 铜锭 ×64 | vault_resonite ×8；经验 30 |
| sky:speed | 加速卡（可选） | sky:cards | 持有 vault_card_speed ×8 | 经验 20 |
| sky:order_gears | 大批下单 | sky:first_order | 持有 齿轮 ×64；持有 circuit ×32 | iron_plate ×32 |
| sky:supply | 常备：部件供货 | sky:order_gears | 交付 齿轮 ×32；交付 circuit ×16 | vault_card_speed ×2；经验 30 |
