# 工程合同（machine:contract）

共 27 个任务。本文件由任务数据生成，不要手改。

| 任务 | 标题 | 前置 | 完成条件 | 奖励 |
| --- | --- | --- | --- | --- |
| machine:ct_desk | 合同台 | machine:co_converter | 放置 contract_desk ×1 | plate_steel ×8 |
| machine:ct_bench | 验收检测台 | machine:ct_desk | 放置 contract_bench ×1 | rod_steel ×8 |
| machine:ct_sign | 第一张合同 | machine:ct_bench | contract:signed ×1 | gear_steel ×8 |
| machine:ct_batch | 逐批抽检 | machine:ct_sign | contract:batch ×1 | rod_steel ×8 |
| machine:ct_sample | 送样免检 | machine:ct_sign | contract:sample ×1 | gear_steel ×8 |
| machine:ct_spares | 车间备件单 | machine:ct_batch | contract:done:spares_steam ×1 | tube_steel ×16 |
| machine:ct_rail | 钢轨与锅炉 | machine:ct_spares、machine:ct_sample | contract:done:rail_boiler ×1 | plate_steel ×32 |
| machine:ct_swap | 向别的区域换购 | machine:ct_sign | contract:swap ×1 | ingot_steel ×16 |
| machine:ct_site | 工地台 | machine:ct_rail | 放置 contract_site ×1 | concrete ×16 |
| machine:ct_substation | 变电站成套 | machine:ct_rail | contract:done:substation ×1 | insulator ×32 |
| machine:ct_server | 机房和仪器 | machine:ct_substation | contract:done:server_hall ×1 | ic_g2 ×16 |
| machine:ct_crates | 成套装箱 | machine:ct_site | contract:crates ×1 | 铁轨 ×16 |
| machine:ct_spares_e | 线路备件单 | machine:ct_substation | contract:done:spares_electric ×1 | copper_busbar ×16 |
| machine:ct_spares_i | 屏幕备件单 | machine:ct_server | contract:done:spares_info ×1 | control_board_t5 ×2 |
| machine:ct_mine_rail1 | 矿区铁路：路基 | machine:ct_crates | contract:phase:mine_rail:1 ×1 | 铁矿 ×64 |
| machine:ct_harbor1 | 港口扩建：打桩 | machine:ct_substation、machine:ct_crates | contract:phase:harbor:1 ×1 | ingot_steel ×32 |
| machine:ct_smart | 整条智能产线 | machine:ct_server | contract:done:smart_line ×1 | servo_motor ×8 |
| machine:ct_remote_station1 | 远方电站：地基 | machine:ct_server、machine:ct_crates | contract:phase:remote_station:1 ×1 | concrete ×32 |
| machine:ct_sea_bridge1 | 跨海大桥：桥墩 | machine:ct_harbor3 | contract:phase:sea_bridge:1 ×1 | ingot_steel ×64 |
| machine:ct_mine_rail2 | 矿区铁路：铺轨 | machine:ct_mine_rail1 | contract:phase:mine_rail:2 ×1 | 煤块 ×64 |
| machine:ct_harbor2 | 港口扩建：面层 | machine:ct_harbor1 | contract:phase:harbor:2 ×1 | tube_steel ×16 |
| machine:ct_remote_station2 | 远方电站：主厂房 | machine:ct_remote_station1 | contract:phase:remote_station:2 ×1 | 煤块 ×64 |
| machine:ct_sea_bridge2 | 跨海大桥：钢梁 | machine:ct_sea_bridge1 | contract:phase:sea_bridge:2 ×1 | ingot_stainless ×32 |
| machine:ct_mine_rail3 | 矿区铁路：车站 | machine:ct_mine_rail2 | contract:done:mine_rail ×1 | plate_steel ×32 |
| machine:ct_harbor3 | 港口扩建：吊装 | machine:ct_harbor2 | contract:done:harbor ×1 | concrete ×32 |
| machine:ct_remote_station3 | 远方电站：升压站 | machine:ct_remote_station2 | contract:done:remote_station ×1 | insulator ×32 |
| machine:ct_sea_bridge3 | 跨海大桥：通车 | machine:ct_sea_bridge2 | contract:done:sea_bridge ×1 | 铁轨 ×32 |
