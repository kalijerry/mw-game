# 管道与面件（logistics:pipes）

共 37 个任务。本文件由任务数据生成，不要手改。

| 任务 | 标题 | 前置 | 完成条件 | 奖励 |
| --- | --- | --- | --- | --- |
| logistics:pipes_pipe | 第一段运输管 |  | 合成 pipe ×1 | 经验 10；plate_brass ×4 |
| logistics:pipes_hopper | 漏斗 |  | 放置 漏斗 ×1 | 经验 10；铁锭 ×4 |
| logistics:pipes_conveyor | 传送带 |  | 放置 传送带 ×1 | 经验 10 |
| logistics:pipes_fluid | 流体管 |  | 放置 fluid_pipe ×1 | 经验 10；copper_plate ×4 |
| logistics:pipes_cover_core | 面件核心 | logistics:pipes_pipe | 合成 part_cover_core_t0 ×1 | 经验 10；plate_brass ×4 |
| logistics:pipes_pump_core | 泵核心 | logistics:pipes_fluid | 合成 part_pump_core_t0 ×1 | 经验 10；齿轮 ×2 |
| logistics:pipes_route | 调度节点 | logistics:pipes_node、logistics:pipes_sorter | 放置 route_node ×1 | 经验 10；pipe_sealed_t0 ×8 |
| logistics:pipes_faster | 提速换管 | logistics:pipes_pipe | 合成 pipe_t2 ×1 | 经验 10；plate_brass ×4 |
| logistics:pipes_check | 单向管 | logistics:pipes_pipe | 放置 pipe_check ×1 | 经验 10 |
| logistics:pipes_seal_ring | 密封圈 | logistics:pipes_pipe | 合成 part_seal_ring ×1 | 经验 10；resin ×4 |
| logistics:pipes_wide | 宽口管 | logistics:pipes_pipe | 合成 pipe_wide_t0 ×1 | 经验 10 |
| logistics:pipes_fluid_fast | 提速流体管 | logistics:pipes_fluid | 合成 fluid_pipe_t3 ×1 | 经验 10 |
| logistics:pipes_push | 推送件 | logistics:pipes_cover_core | 合成 cover_push_t0 ×1 | 经验 10 |
| logistics:pipes_pump | 液泵件 | logistics:pipes_pump_core | 合成 cover_pump_t0 ×1 | 经验 10 |
| logistics:pipes_route_supply | 供货模块 | logistics:pipes_route | 合成 route_mod_supply ×1 | 经验 10；iron_plate ×2 |
| logistics:pipes_route_receive | 收货模块 | logistics:pipes_route | 合成 route_mod_receive ×1 | 经验 10；iron_plate ×2 |
| logistics:pipes_mesh | 滤网片 | logistics:pipes_pipe | 合成 part_mesh ×1 | 经验 10；wire ×4 |
| logistics:pipes_sealed | 封闭管 | logistics:pipes_seal_ring | 放置 pipe_sealed_t0 ×1 | 经验 10；part_seal_ring ×2 |
| logistics:pipes_wide_sealed | 宽口封闭管 | logistics:pipes_wide、logistics:pipes_seal_ring | 合成 pipe_wide_sealed_t0 ×1 | 经验 10 |
| logistics:pipes_head | 抽取头 | logistics:pipes_pipe | 合成 part_extract_head ×1 | 经验 10；齿轮 ×4 |
| logistics:pipes_valve | 分流阀芯 | logistics:pipes_pipe | 合成 part_valve ×1 | 经验 10；iron_rod ×4 |
| logistics:pipes_route_maintain | 维持模块 | logistics:pipes_route_supply | 合成 route_mod_maintain ×1 | 经验 10；iron_plate ×2 |
| logistics:pipes_route_extract | 抽出模块 | logistics:pipes_route_receive、logistics:pipes_head | 合成 route_mod_extract_t0 ×1 | 经验 10；part_extract_head ×1 |
| logistics:pipes_filter | 过滤管 | logistics:pipes_mesh | 放置 pipe_filter ×1 | 经验 10；iron_rod ×4 |
| logistics:pipes_limiter | 限流管 | logistics:pipes_mesh | 放置 pipe_limiter ×1 | 经验 10；齿轮 ×2 |
| logistics:pipes_extractor | 抽取管 | logistics:pipes_head | 放置 pipe_extractor ×1 | 经验 10；plate_brass ×4 |
| logistics:pipes_fork | 分叉管 | logistics:pipes_valve | 放置 pipe_fork ×1 | 经验 10 |
| logistics:pipes_route_desk | 请求桌 | logistics:pipes_route_maintain | 放置 route_desk_block ×1 | 经验 10；玻璃 ×2 |
| logistics:pipes_route_sweep | 清扫模块 | logistics:pipes_route_extract | 合成 route_mod_sweep ×1 | 经验 10 |
| logistics:pipes_near | 就近节点 | logistics:pipes_node | 放置 transfer_node_near ×1 | 经验 10；pipe_sealed_t0 ×8 |
| logistics:pipes_node | 传输节点 | logistics:pipes_extractor | 放置 transfer_node ×1 | 经验 10；wire ×6 |
| logistics:pipes_even | 均衡节点 | logistics:pipes_node、logistics:pipes_mesh | 放置 transfer_node_even ×1 | 经验 10；part_valve ×1 |
| logistics:pipes_sorter | 分拣管 | logistics:pipes_valve、logistics:pipes_filter | 放置 pipe_sorter ×1 | 经验 10；plate_brass ×6 |
| logistics:pipes_route_kit | 模块扩位件 | logistics:pipes_route_supply、logistics:pipes_route_receive | 合成 route_slot_kit ×1 | 经验 10；iron_rod ×2 |
| logistics:pipes_route_terminus | 兜底模块 | logistics:pipes_route_sweep | 合成 route_mod_terminus ×1 | 经验 10；木板 ×8 |
| logistics:pipes_boost | 节点提速件 | logistics:pipes_node | 合成 transfer_boost_kit ×1 | 经验 10 |
| logistics:pipes_retriever | 取回节点 | logistics:pipes_node | 放置 transfer_retriever ×1 | 经验 10；part_extract_head ×1 |
