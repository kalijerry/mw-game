# 第一章：到自动下单（light:first_order_road）

共 43 个任务。本文件由任务数据生成，不要手改。

| 任务 | 标题 | 前置 | 完成条件 | 奖励 |
| --- | --- | --- | --- | --- |
| light:workbench | 工作台 |  | 持有 工作台 ×1 | 经验 5 |
| light:bed | 过夜（可选） | light:workbench | 持有 床 ×1 | 经验 5 |
| light:stone_kit | 石质工具 | light:workbench | 持有 石镐 或 铜镐 ×1 | 火把 ×8 |
| light:furnace | 熔炉 | light:workbench | 持有 熔炉 ×1 | 煤块 ×8 |
| light:copper | 第一种金属 | light:stone_kit、light:furnace | 持有 铜锭 ×8 | 铜矿 ×4 |
| light:strap | 扩一扩背包（可选） | light:furnace | 持有 扩容背带 或 布袋 或 皮背包 或 加固背包 ×1 | 经验 10 |
| light:copper_armor | 铜甲（可选） | light:copper | 持有 铜胸甲 或 铜头盔 或 铜护腿 或 铜靴子 ×1 | 烤鱼 ×4 |
| light:copper_pick | 铜镐 | light:copper | 持有 铜镐 或 青铜镐 ×1 | 经验 5 |
| light:hammer | 矿锤（可选） | light:copper | 持有 铜矿锤 或 铁矿锤 ×1；合成 copper_dust 或 iron_dust ×16 | 铜矿 ×8 |
| light:iron | 铁 | light:copper_pick | 持有 铁锭 ×32 | 铁矿 ×8 |
| light:more_metals | 锡、锌、镍（可选） | light:iron_pick | 持有 ingot_tin 或 ingot_zinc 或 ingot_nickel ×8 | 经验 10 |
| light:iron_pick | 铁镐 | light:iron | 持有 铁镐 ×1 | 经验 10 |
| light:gear | 传动件 | light:iron | 持有 齿轮 ×4；持有 linkage ×2 | 铁锭 ×8 |
| light:storage | 分类存放（可选） | light:iron | 持有 drawer_1 或 drawer_2 或 drawer_4 或 chest_iron ×1 | 储物箱 ×2 |
| light:first_power | 第一份动力 | light:gear | 持有 waterwheel_t0 或 wind_hub 或 waterwheel_t1 ×1 | 经验 15 |
| light:crusher | 粉碎机 | light:gear | 持有 crusher ×1 | 铁矿 ×16 |
| light:hopper | 漏斗 | light:iron | 持有 漏斗 ×2 | 铁锭 ×5 |
| light:resonite | 共振晶 | light:iron_pick | 持有 vault_resonite ×12 | 经验 20 |
| light:double_ore | 翻倍的铁 | light:crusher、light:first_power | 持有 iron_dust ×32 | 经验 15 |
| light:charged | 充能共振晶 | light:resonite | 持有 vault_resonite_charged ×8 | vault_resonite_charged ×1 |
| light:press | 压机 | light:double_ore | 持有 press ×1 | 铜锭 ×8 |
| light:ore_line | 不用看管的粉碎线 | light:double_ore、light:hopper | 放置 crusher ×1；放置 漏斗 ×2 | 铁锭 ×16 |
| light:generator | 发电机 | light:plates | 持有 generator ×1 | 煤块 ×32 |
| light:plates | 铁板和线 | light:press | 持有 iron_plate ×8；持有 wire ×16 | 经验 10 |
| light:sand | 成堆的沙子 | light:crusher | 持有 细沙 ×32 | 细沙 ×16 |
| light:cable | 接上电 | light:generator | 持有 cable 或 cable_t0 ×8 | cable ×8 |
| light:circuit | 电路 | light:plates | 持有 circuit ×4 | 经验 15 |
| light:silicon | 硅板 | light:sand | 持有 vault_silicon ×8 | vault_silicon ×2 |
| light:more_power | 再添一台（可选） | light:cable | 持有 generator 或 wind_hub 或 waterwheel_t1 或 generator_t2 ×2 | 煤块 ×32 |
| light:assembler | 组装机 | light:circuit | 持有 assembler ×1 | 齿轮 ×4 |
| light:stamper | 压印机 | light:circuit、light:press、light:resonite | 持有 vault_stamper ×1 | 经验 20 |
| light:charger | 充能器（可选） | light:cable、light:charged | 持有 vault_charger ×1 | 经验 15 |
| light:processors | 三种处理器 | light:stamper、light:silicon、light:charged | 持有 vault_proc_path ×2；持有 vault_proc_count ×2；持有 vault_proc_orch ×1 | vault_silicon ×4 |
| light:hub | 枢纽核 | light:processors | 持有 vault_hub_core ×1 | 经验 20 |
| light:rack | 机柜和存储盘 | light:processors | 持有 vault_rack ×1；持有 vault_disk_1 ×1 | vault_line_light ×8 |
| light:terminal | 合成终端 | light:hub、light:rack | 持有 vault_term_craft ×1 | 经验 30 |
| light:ports | 进出口（可选） | light:rack | 持有 vault_port_in 或 vault_port_out 或 vault_port_ext ×1 | 经验 15 |
| light:card_term | 编码终端 | light:terminal | 持有 vault_term_card ×1；持有 vault_rcard_blank ×4 | vault_rcard_blank ×4 |
| light:maker | 自动装配台 | light:terminal、light:assembler | 持有 vault_assembler ×1 | 经验 20 |
| light:feed | 供料口 | light:terminal | 持有 vault_port_feed ×1 | 经验 20 |
| light:feed_term | 供料终端 | light:maker、light:feed | 持有 vault_term_feed ×1 | 经验 20 |
| light:brain | 处理核（可选） | light:terminal | 持有 vault_proc_core_t1 ×1 | 经验 20 |
| light:first_order | 第一次自动下单 | light:card_term、light:maker、light:feed、light:feed_term | vault:order_done ×1 | 任选：vault_disk_1 ×2 / vault_card_speed ×2 / generator ×2 |
