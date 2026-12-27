# 外域前哨（endgame:outpost）

共 22 个任务。本文件由任务数据生成，不要手改。

| 任务 | 标题 | 前置 | 完成条件 | 奖励 |
| --- | --- | --- | --- | --- |
| endgame:op_console | 立一座前哨 |  | 合成 前哨控制台 ×1；放置 前哨控制台 ×1 | 玻璃 ×8 |
| endgame:op_solar | 先有电 | endgame:op_console | 放置 日照板 ×2 | 铜锭 ×8 |
| endgame:op_ice | 就地化冰 | endgame:op_console | 放置 化冰机 ×1 | 铜锭 ×8 |
| endgame:op_thermal | 挡住冷热 | endgame:op_solar | 放置 温控机 ×1 | plate_aluminum ×6 |
| endgame:op_scrubber | 把呼出的气除掉 | endgame:op_solar | 放置 除碳机 ×1 | coke ×8 |
| endgame:op_oxygen | 自己造氧 | endgame:op_solar | 放置 舱用制氧机 ×1 | 玻璃 ×8 |
| endgame:op_coal | 除下的碳当燃料 | endgame:op_scrubber | 交付 煤块 ×32 | oxidizer ×8 |
| endgame:op_grow | 种植舱 | endgame:op_scrubber、endgame:op_oxygen | 放置 种植舱 ×1 | 泥土 ×16 |
| endgame:op_recycle | 灰水回收 | endgame:op_oxygen | 放置 水回收机 ×1 | control_board_t2 ×1 |
| endgame:op_soil | 就地造土 | endgame:op_console | 合成 泥土 ×12 | 冰 ×8 |
| endgame:op_near_food | 近外域的收成 | endgame:op_grow | 交付 浆果干 ×16 | suit_recharge_pack ×2 |
| endgame:op_brine | 蒸干盐水 | endgame:op_recycle | 放置 盐水蒸干炉 ×1 | 岩石 ×16 |
| endgame:op_expand | 就地扩种 | endgame:op_soil、endgame:op_loop | 合成 玻璃 ×16；放置 种植舱 ×4 | plate_aluminum ×8 |
| endgame:op_far_food | 远外域另立一站 | endgame:op_near_food | 交付 菇干 ×16 | suit_recharge_pack ×2 |
| endgame:op_loop | 闭环住下 | endgame:op_grow、endgame:op_brine、endgame:op_thermal | 放置 日照板 ×16；放置 种植舱 ×3 | plate_aluminum ×16 |
| endgame:op_pair | 两站互供 | endgame:op_expand | 放置 前哨控制台 ×2；放置 化冰机 ×2 | plate_aluminum ×12 |
| endgame:op_trade | 两站互供 | endgame:op_far_food、endgame:op_near_food | 交付 浆果干 ×32；交付 菇干 ×32 | fuel_cell ×4；经验 30 |
| endgame:op_port | 回程带货 | endgame:op_loop | 放置 voyage_cargo_console ×1；放置 voyage_drill ×2 | coke ×32 |
| endgame:op_windows | 按班备燃料 | endgame:op_port | 合成 fuel_cell ×8 | oxidizer ×16 |
| endgame:op_payload | 一舱多装 | endgame:op_windows | 交付 cargo_liner ×8 | fuel_cell ×8 |
| endgame:op_backhaul | 空舱不空回 | endgame:op_payload | voyage:ice_supplied ×32 | coke ×24 |
| endgame:op_openloop | 开环补给线 | endgame:op_backhaul | voyage:ice_supplied ×320 | cargo_liner ×4 |
