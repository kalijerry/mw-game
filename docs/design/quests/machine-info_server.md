# 服务器装配（machine:info_server）

共 24 个任务。本文件由任务数据生成，不要手改。

| 任务 | 标题 | 前置 | 完成条件 | 奖励 |
| --- | --- | --- | --- | --- |
| machine:srv_press | 多层板压机 | machine:ti_plate | 放置 board_press ×1 | copper_foil ×16 |
| machine:srv_mlb4 | 四层线路板 | machine:srv_press | 持有 mlb_4 ×8 | copper_foil ×8 |
| machine:srv_dimm | 内存条贴装线 | machine:srv_mlb4 | 放置 dimm_line ×1 | smd_cap ×16 |
| machine:srv_psu | 电源模块台 | machine:srv_mlb4 | 放置 psu_bench ×1 | smd_choke ×16 |
| machine:srv_braze | 冷板钎焊炉 | machine:ti_plate | 放置 coldplate_furnace ×1 | tube_copper ×8 |
| machine:srv_fin | 风冷鳍片 | machine:srv_braze | 持有 heatsink_fin ×4 | plate_steel ×8 |
| machine:srv_mlb8 | 八层线路板 | machine:srv_mlb4 | 持有 mlb_8 ×4 | copper_foil ×8 |
| machine:srv_memory | 备齐内存 | machine:srv_dimm | 持有 memory_stick ×16 | smd_cap ×8 |
| machine:srv_supply | 给机房供电件 | machine:srv_psu | 交付 psu_module ×8 | smd_choke ×8 |
| machine:srv_plates | 水冷板 | machine:srv_braze | 持有 cold_plate ×8 | copper_plate ×8 |
| machine:srv_mainline | 主板总装线 | machine:srv_mlb8 | 放置 mainboard_line ×1 | ic_g2 ×8 |
| machine:srv_mlb12 | 十二层线路板 | machine:srv_mlb8 | 持有 mlb_12 ×2 | copper_foil ×8 |
| machine:srv_mainboard | 服务器主板 | machine:srv_mainline | 持有 server_mainboard ×4 | ic_g2 ×8 |
| machine:srv_accel_board | 加速型主板 | machine:srv_mlb12 | 持有 accel_mainboard ×2 | ic_g2 ×8 |
| machine:srv_bench | 五档服务器装配台 | machine:srv_mainboard、machine:srv_memory、machine:srv_supply、machine:srv_plates | 放置 dc_bench_t5 ×1 | plate_steel ×16 |
| machine:srv_accel_rack | 加速型机柜 | machine:srv_accel_board | 放置 dc_rack_accel ×1 | plate_steel ×16 |
| machine:srv_bare | 待老化整机 | machine:srv_bench | 持有 server_bare ×8 | plate_steel ×16 |
| machine:srv_burnin | 整机老化架 | machine:srv_bare | 放置 dc_burnin_t5 ×1 | memory_stick ×4 |
| machine:srv_ship | 交付服务器 | machine:srv_burnin | 交付 server_node ×8 | memory_stick ×4 |
| machine:srv_sched_bench | 调度机装配台 | machine:srv_ship | 放置 dc_bench_sched ×1 | memory_stick ×4 |
| machine:srv_air_rack | 风冷机柜 | machine:srv_ship | 放置 dc_rack_air ×1 | heatsink_fin ×4 |
| machine:srv_sched_node | 调度型服务器 | machine:srv_sched_bench | 持有 server_node_sched ×2 | memory_stick ×4 |
| machine:srv_retired | 退役回收 | machine:srv_air_rack | 持有 retired_server ×2 | copper_plate ×8 |
| machine:srv_sched_rack | 调度机柜 | machine:srv_sched_node | 放置 dc_rack_sched ×1 | plate_steel ×16 |
