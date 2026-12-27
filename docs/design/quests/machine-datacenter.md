# 数据中心（machine:datacenter）

共 11 个任务。本文件由任务数据生成，不要手改。

| 任务 | 标题 | 前置 | 完成条件 | 奖励 |
| --- | --- | --- | --- | --- |
| machine:dc_terminal | 围一间机房 |  | 放置 plant_terminal_data ×1 | plate_steel ×32 |
| machine:dc_bench | 服务器装配台 | machine:dc_terminal | 放置 dc_bench_t5 或 dc_bench_t6 ×1 | ic_g3 ×8 |
| machine:dc_server | 第一批服务器 | machine:dc_bench | 持有 server_node ×4 | control_board_t5 ×4 |
| machine:dc_rack | 上架通电 | machine:dc_server | 放置 dc_rack_t6 ×2 | plate_steel ×32 |
| machine:dc_tower | 冷却塔闭环 | machine:dc_rack | 放置 dc_tower_t6 ×1 | ic_g3 ×16 |
| machine:dc_switch | 算力进库网 | machine:dc_tower | 放置 dc_switch_t6 ×1 | control_board_t5 ×8 |
| machine:dc_spares | 备一箱服务器 | machine:dc_switch | 交付 server_node ×16 | optical_module ×4 |
| machine:dc_optical_bench | 光模块装配台 | machine:dc_spares | 放置 dc_bench_optical ×1 | optical_module ×8 |
| machine:dc_optical_server | 光互连服务器 | machine:dc_optical_bench | 持有 server_node_optical ×4 | optical_fiber ×32 |
| machine:dc_optical_rack | 接光纤布机柜 | machine:dc_optical_server | 放置 dc_rack_optical ×4 | plate_steel ×64 |
| machine:dc_optical_stock | 长期供货 | machine:dc_optical_rack | 交付 server_node_optical ×32 | optical_module ×16 |
