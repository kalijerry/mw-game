# 工厂：物流（light:fac_logistics）

共 81 个任务。本文件由任务数据生成，不要手改。

| 任务 | 标题 | 前置 | 完成条件 | 奖励 |
| --- | --- | --- | --- | --- |
| light:log_buffered_line | 带缓冲的产线 |  | 放置 储物箱 ×2；放置 漏斗 ×4 | iron_plate ×4 |
| light:route_supply | 供货模块（可选） | light:log_route | route:module/supply ×1 | wire ×8 |
| light:route_terminus | 兜底模块（可选） | light:route_sweep | route:module/terminus ×1 | plate_aluminum ×4 |
| light:log_chest3 | 金属箱 | light:log_buffered_line | 持有 chest_copper 或 chest_iron ×1 | 铁锭 ×4 |
| light:log_vacuum | 吸物箱（可选） | light:log_buffered_line | 持有 chest_vacuum ×1 | plate_aluminum ×4 |
| light:log_display | 展示箱（可选） | light:log_buffered_line | 持有 chest_display ×1 | 经验 8 |
| light:log_pipe | 运输管 二档 | light:log_buffered_line | 持有 pipe_t1 ×32 | 齿轮 ×4 |
| light:log_conveyor | 传送带线 | light:log_buffered_line | 放置 传送带 ×16；放置 储物箱 ×2 | 铁锭 ×4 |
| light:log_rail | 铺轨道 | light:log_buffered_line | 放置 铁轨 ×32 | 铁锭 ×5 |
| light:log_supply_chest | 供应储物箱 | light:log_buffered_line | 交付 储物箱 ×8 | 铁锭 ×16 |
| light:log_highbay | 立体仓库（可选） | light:log_push_up | 放置 warehouse_desk_t4 ×1；放置 stacker_crane_t4 ×1；放置 high_rack_t4 ×4 | iron_plate ×8 |
| light:route_receive | 收货模块（可选） | light:route_supply | route:module/receive ×1 | 齿轮 ×8 |
| light:log_chest_big | 大储物箱（可选） | light:log_chest3 | 持有 chest_t2 或 chest_t3 ×1 | plate_steel ×4 |
| light:log_blast | 防爆柜和防爆罐（可选） | light:log_chest3 | 持有 chest_blast ×1；持有 tank_blast ×1 | 经验 11 |
| light:log_drawer_wall | 抽屉墙 | light:log_chest3 | 放置 drawer_1 ×8 | 铁锭 ×4 |
| light:log_pipe2 | 运输管 三档（可选） | light:log_pipe | 持有 pipe_t2 ×32 | circuit ×4 |
| light:log_sealed | 封闭物品管 T0（可选） | light:log_pipe | 持有 pipe_sealed_t0 ×16 | 经验 11 |
| light:log_wide | 宽口物品管 T0（可选） | light:log_pipe | 持有 pipe_wide_t0 ×16 | 经验 11 |
| light:log_drive | 抽取动力 | light:log_pipe | 持有 hand_crank_t0 或 clockwork_box ×1 | plate_brass ×4 |
| light:log_fluid | 流体管 一档 | light:log_pipe | 持有 fluid_pipe ×32 | iron_tube ×4 |
| light:log_arm | 带边机械臂 | light:log_conveyor | 放置 机械臂 ×2；放置 传送带 ×4 | cloth ×4 |
| light:log_quarry | 采石机（可选） | light:log_conveyor | 持有 采石机 ×1 | 齿轮 ×4 |
| light:log_cart | 矿车 | light:log_rail | 持有 矿车 ×3 | 铜锭 ×6 |
| light:log_supply_pipe | 供应物品管 | light:log_pipe | 交付 pipe_t1 ×32 | 铁锭 ×32 |
| light:log_supply_rail | 供应铁轨 | light:log_rail | 交付 铁轨 ×32 | 铁锭 ×16 |
| light:route_maintain | 维持模块（可选） | light:route_receive | route:module/maintain ×1 | plate_aluminum ×8 |
| light:log_drawer_hub | 自动归柜 | light:log_drawer_wall | 放置 drawer_hub ×1；放置 漏斗 ×1 | plate_brass ×4 |
| light:log_drawer_split | 分格柜（可选） | light:log_drawer_wall | 持有 drawer_2 或 drawer_4 或 drawer_slim_2 或 drawer_slim_4 ×1 | 经验 14 |
| light:log_pipe_top | 高档物品管（可选） | light:log_pipe2 | 放置 pipe_t3 或 pipe_t4 或 pipe_t5 或 pipe_t6 或 pipe_t7 ×16 | plate_titanium ×4 |
| light:log_extract | 抽取管 | light:log_drive | 持有 pipe_extractor ×1 | iron_rod ×4 |
| light:log_tank | 供水站 | light:log_fluid | 放置 tank ×1；放置 fluid_pipe ×8；放置 water_pump_t1 ×1 | iron_plate ×4 |
| light:log_fluid2 | 流体管 三档（可选） | light:log_fluid | 持有 fluid_pipe_t2 ×32 | copper_plate ×4 |
| light:log_belt_cell | 带喂冲压位 | light:log_arm | 放置 机械臂 ×1；放置 press ×1；放置 传送带 ×8 | plate_brass ×4 |
| light:log_crafter | 自动合成器（可选） | light:log_arm | 持有 自动合成器 ×1 | 铁锭 ×4 |
| light:log_quarry_line | 自动采沙线（可选） | light:log_quarry | 放置 采石机 ×1；放置 传送带 ×8；放置 crusher ×1 | plate_brass ×4 |
| light:log_packer | 打包与拆包（可选） | light:log_arm | 持有 parcel_packer ×1；持有 parcel_unpacker ×1 | cloth ×4 |
| light:log_booster | 加速铁轨（可选） | light:log_cart | 持有 加速铁轨 ×8 | 铜锭 ×6 |
| light:log_dock | 装卸码头（可选） | light:log_cart | 持有 dock_in ×1；持有 dock_out ×1 | circuit ×4 |
| light:log_net_drawer | 抽屉墙入网 | light:log_drawer_wall | 放置 vault_port_ext ×1；放置 drawer_1 ×1 | 经验 14 |
| light:route_desk | 请求台模块（可选） | light:route_supply | route:module/desk ×1 | iron_plate ×8 |
| light:log_drawer_up | 加深与换算（可选） | light:log_drawer_hub | 持有 drawer_depth_kit ×1；持有 drawer_convert ×1 | iron_plate ×4 |
| light:log_auto_pipe | 自动搬运线 | light:log_extract、light:log_drawer_hub | 放置 pipe_extractor ×1；放置 clockwork_box ×1；放置 pipe_t1 ×8 | plate_brass ×4 |
| light:log_filter | 过滤管和过滤卡 | light:log_extract | 持有 pipe_filter ×1；持有 filter_card ×1 | plate_aluminum ×4 |
| light:log_fork | 分叉管 | light:log_extract | 持有 pipe_fork ×1 | iron_rod ×4 |
| light:log_check | 单向管（可选） | light:log_extract | 持有 pipe_check ×1 | 铁锭 ×4 |
| light:log_limit | 限量管（可选） | light:log_extract | 持有 pipe_limiter ×1 | 齿轮 ×4 |
| light:log_buffer | 缓冲喂料 | light:log_extract | 放置 buffer_chest_t0 ×1；放置 熔炉 ×2 | plate_brass ×6 |
| light:log_tank2 | 二档储罐（可选） | light:log_tank | 持有 tank_t2 ×1 | copper_plate ×4 |
| light:log_bucket | 桶和液位板（可选） | light:log_tank | 持有 桶 ×4；持有 fluid_gauge ×1 | 铁锭 ×4 |
| light:log_push | 推送件 T0 | light:log_extract | 持有 cover_push_t0 ×4 | wire ×4 |
| light:log_belt_stock | 流水线铁板 | light:log_belt_cell | 持有 iron_plate ×128 | 铁锭 ×4 |
| light:log_dock_fluid | 流体与供电码头（可选） | light:log_dock | 持有 dock_fluid_in ×1；持有 dock_fluid_out ×1；持有 dock_power ×1 | plate_steel ×6 |
| light:log_net_belt | 流水线入库 | light:log_belt_cell | 放置 传送带 ×4；放置 vault_port_in ×1 | plate_brass ×4 |
| light:log_net_quarry | 采石入库（可选） | light:log_quarry_line | 放置 采石机 ×1；放置 vault_port_in ×1 | 铁锭 ×4 |
| light:route_desk_block | 请求桌（可选） | light:route_desk | 放置 route_desk_block ×1 | iron_plate ×4 |
| light:log_filter_big | 高级过滤卡（可选） | light:log_filter | 持有 filter_card_wide 或 filter_card_snapshot ×1 | plate_aluminum ×4 |
| light:log_sorter | 分拣管 | light:log_filter、light:log_fork | 持有 pipe_sorter ×1 | circuit ×4 |
| light:log_disposal | 弃物槽和弃液槽（可选） | light:log_filter | 持有 disposal_bin ×1；持有 disposal_sink ×1 | 齿轮 ×4 |
| light:log_buffer2 | 高档缓冲箱（可选） | light:log_buffer | 持有 buffer_chest_t1 或 buffer_chest_t2 ×1 | plate_aluminum ×6 |
| light:log_mass_tank | 大容量罐（可选） | light:log_tank2 | 持有 mass_tank_t0 ×1 | plate_steel ×6 |
| light:log_fluid_top | 高档流体管（可选） | light:log_fluid2、light:log_tank2 | 持有 fluid_pipe_t3 或 fluid_pipe_t4 或 fluid_pipe_t5 或 fluid_pipe_t6 或 fluid_pipe_t7 ×32 | circuit ×4 |
| light:log_push_line | 自动出料机 | light:log_push | 放置 crusher ×1；放置 储物箱 ×1；放置 pipe_t1 ×4 | 齿轮 ×4 |
| light:log_push_up | 高档推送件（可选） | light:log_push | 持有 cover_push_t1 或 cover_push_t2 或 cover_push_t3 ×1 | plate_tungsten ×4 |
| light:log_cover_pump | 液泵件 T0（可选） | light:log_push、light:log_fluid | 持有 cover_pump_t0 ×1 | plate_brass ×4 |
| light:log_dispatch | 中转节点 | light:log_auto_pipe | 持有 transfer_node ×1 | circuit ×4 |
| light:log_meter | 定量件（可选） | light:log_push | 持有 cover_meter ×1 | plate_aluminum ×4 |
| light:log_switch | 开关件（可选） | light:log_push | 持有 cover_switch ×1 | iron_rod ×4 |
| light:log_sigcover | 信号件（可选） | light:log_push | 持有 cover_signal ×1 | wire ×4 |
| light:log_readout | 读数面件（可选） | light:log_push | 持有 cover_readout ×1 | plate_aluminum ×4 |
| light:log_inline_filter | 直插过滤器（可选） | light:log_filter | 持有 inline_filter ×1 | iron_rod ×4 |
| light:log_inline_split | 直插分配器（可选） | light:log_fork | 持有 inline_splitter ×1 | 齿轮 ×4 |
| light:log_inline_reg | 直插调节器（可选） | light:log_filter | 持有 inline_regulator ×1 | plate_brass ×4 |
| light:route_extract | 抽出模块（可选） | light:route_receive | route:module/extract_t0 ×1 | 齿轮 ×8 |
| light:log_route | 调度节点 | light:log_dispatch、light:log_sorter | 持有 route_node ×2 | plate_titanium ×6 |
| light:log_freq | 同频箱（可选） | light:log_dispatch | 持有 freq_chest ×2 | wire ×4 |
| light:log_lock | 容器锁（可选） | light:log_dispatch | 持有 container_lock ×1 | 齿轮 ×4 |
| light:log_recipe_feed | 配方过滤器（可选） | light:log_inline_filter | 持有 inline_recipe_filter ×1 | iron_rod ×4 |
| light:route_sweep | 清扫模块（可选） | light:route_receive | route:module/sweep ×1 | wire ×8 |
| light:log_orderer | 手持请求器（可选） | light:log_route | 持有 route_remote_orderer ×1 | wire ×4 |
| light:log_program | 程序盘（可选） | light:log_route | 持有 dispatch_disk ×1 | plate_titanium ×4 |
| light:log_freq_pouch | 同频随身袋（可选） | light:log_freq | 持有 freq_pouch ×1 | plate_titanium ×4 |
