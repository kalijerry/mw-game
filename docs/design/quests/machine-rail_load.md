# 装卸与编组（machine:rail_load）

共 19 个任务。本文件由任务数据生成，不要手改。

| 任务 | 标题 | 前置 | 完成条件 | 奖励 |
| --- | --- | --- | --- | --- |
| machine:rail_chute | 矿石漏斗仓 |  | 放置 rail_chute ×2 | iron_plate ×16 |
| machine:rail_arm | 装卸鹤管 |  | 放置 rail_arm ×2 | pipe ×16 |
| machine:rail_box_crane | 集装箱吊 |  | 放置 rail_box_crane ×2 | plate_steel ×8 |
| machine:rail_cold_dock | 冷藏月台 |  | 放置 rail_cold_dock ×2 | pipe ×8 |
| machine:rail_gantry | 长大件龙门吊 |  | 放置 rail_gantry ×2 | plate_steel ×8 |
| machine:rail_tippler | 翻车机 | machine:rail_chute | 放置 rail_tippler ×2 | gear_brass ×4 |
| machine:rail_tank_wagon | 罐车 | machine:rail_arm | 持有 rail_wagon_tank ×2 | iron_plate ×16 |
| machine:rail_container_wagon | 集装箱平车 | machine:rail_box_crane | 持有 rail_wagon_container ×2 | gear_brass ×4 |
| machine:rail_long_wagon | 长大货物车 | machine:rail_gantry | 持有 rail_wagon_long ×2 | gear_brass ×4 |
| machine:rail_coal | 运煤专列 | machine:rail_tippler | rail:hauled/coal ×1024 | 煤块 ×64 |
| machine:rail_crude | 原油外运 | machine:rail_tank_wagon | rail:hauled/crude_oil ×320 | plate_brass ×16 |
| machine:rail_cement | 水泥进城 | machine:rail_container_wagon | rail:hauled/cement ×512 | 木板 ×32 |
| machine:rail_bread | 冷链专列 | machine:rail_cold_dock | rail:hauled/bread ×256 | iron_plate ×32 |
| machine:rail_steel | 钢板外运 | machine:rail_long_wagon | rail:hauled/plate_steel ×512 | plate_steel ×16 |
| machine:rail_iron_ore | 运铁矿 | machine:rail_coal | rail:hauled/iron_ore ×2048 | 砾石 ×64 |
| machine:rail_mixed | 混编出发 | machine:rail_cement、machine:rail_tank_wagon | rail:mixed ×1 | rail_track ×64 |
| machine:rail_bulk_total | 万件运量 | machine:rail_iron_ore、machine:rail_crude、machine:rail_cement | rail:hauled ×10000 | rail_track ×64 |
| machine:rail_mixed_many | 编组调度 | machine:rail_mixed | rail:mixed ×20 | gear_brass ×8 |
| machine:rail_supply | 长期供货（可选） | machine:rail_bulk_total | rail:hauled ×4096 | 煤块 ×64 |
