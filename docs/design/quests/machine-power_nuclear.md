# 裂变与后处理（machine:power_nuclear）

共 30 个任务。本文件由任务数据生成，不要手改。

| 任务 | 标题 | 前置 | 完成条件 | 奖励 |
| --- | --- | --- | --- | --- |
| machine:fission_core | 裂变堆芯 |  | 放置 fission_core_controller_t3 ×1 | ingot_steel ×8 |
| machine:steam_loop | 堆热产汽 | machine:fission_core | 放置 fission_heat_sink ×4；放置 turbine_controller_t3 ×1 | ingot_steel ×8 |
| machine:enriched | 富集燃料堆 | machine:fission_core | 放置 enriched_reactor_controller_t4 ×1 | 经验 80 |
| machine:pool_core | 池式大堆芯 | machine:steam_loop | 放置 pool_core_controller_t6 ×1 | ingot_steel ×16 |
| machine:fuel_basin | 乏燃料水池 | machine:pool_core | 放置 fuel_basin_controller_t6 ×1 | ingot_lead ×8 |
| machine:grand_turbine | 整机汽轮机组 | machine:pool_core | 放置 grand_turbine_controller_t6 ×1 | 经验 80 |
| machine:dry_store | 干式贮存 | machine:fuel_basin | 放置 dry_store_controller_t6 ×1 | 经验 40 |
| machine:cycle_ports | 给贮存场接料 | machine:dry_store | 放置 port_item_in ×1；放置 port_item_out ×1；放置 port_energy_t3 ×1 | 齿轮 ×1 |
| machine:cycle_grip | 换料夹钳 | machine:dry_store | 机器产出 rod_tongs ×1 | plate_steel ×1 |
| machine:cycle_salt | 第一槽盐 | machine:dry_store | 机器产出 salt ×4 | wire ×4 |
| machine:cycle_source | 源棒装配 | machine:cycle_grip | 机器产出 source_rod_t1 ×1 | circuit ×1 |
| machine:cycle_drive | 分电加速 | machine:cycle_source | 机器产出 accelerator_t1 ×1 | wire ×2 |
| machine:cycle_first | 第一批熔盐燃料 | machine:cycle_ports、machine:cycle_salt、machine:cycle_source | 持有 source_rod_depleted ×1；持有 fission_rod_spent ×1 | plate_steel ×2 |
| machine:cycle_processor | 废盐不外排 | machine:cycle_first | 持有 fuel_salt_processor_t4 ×1 | circuit ×1 |
| machine:cycle_extract | 乏棒分流 | machine:cycle_first | 机器产出 decay_pellet ×1 | iron_plate ×2 |
| machine:cycle_cell | 余热电池 | machine:cycle_first | 持有 decay_generator_t1 ×1；持有 decay_pellet ×1 | wire ×2 |
| machine:cycle_basin | 凑齐一组冷却棒 | machine:cycle_first | 持有 fission_rod_cooled ×9 | plate_steel ×1 |
| machine:cycle_return | 增殖盐回流 | machine:cycle_processor | 持有 salt ×3；持有 source_rod_t1 ×3 | wire ×4 |
| machine:cycle_spent | 阶梯降功率 | machine:cycle_cell | 持有 decay_pellet_spent ×1 | 齿轮 ×1 |
| machine:cycle_together | 两路余热并供 | machine:cycle_basin、machine:cycle_cell | 持有 fission_rod_cooled ×9；持有 decay_pellet ×2 | iron_plate ×2 |
| machine:cycle_stock | 调节器看库存 | machine:cycle_drive、machine:cycle_return | 机器产出 regulator ×1 | circuit ×1 |
| machine:cycle_rapid | 用出力换速度 | machine:cycle_drive、machine:cycle_processor | 持有 accelerator_t2 或 accelerator_t3 ×1 | 齿轮 ×1 |
| machine:cycle_yield | 一棒多块 | machine:cycle_return | 持有 source_rod_t2 或 source_rod_t3 ×1 | wire ×4 |
| machine:cycle_rebuild | 旧件再装配 | machine:cycle_spent、machine:cycle_first | 持有 source_rod_depleted ×1；持有 decay_pellet_spent ×1；机器产出 source_rod_t1 ×1 | plate_steel ×1 |
| machine:cycle_aged | 陈化出库 | machine:cycle_together | 持有 fission_rod_aged ×9 | 齿轮 ×1 |
| machine:cycle_dispatch | 清空积货 | machine:cycle_stock、machine:cycle_yield | 交付 decay_pellet ×4 | plate_steel ×1 |
| machine:cycle_reserve | 偏远站夜班（可选） | machine:cycle_extract、machine:cycle_spent | 交付 decay_pellet ×5；交付 decay_generator_t1 ×1 | plate_titanium ×1 |
| machine:cycle_parallel | 快慢分线 | machine:cycle_rapid、machine:cycle_dispatch | 放置 dry_store_controller_t6 ×1；持有 rod_tongs ×2；持有 accelerator_t1 或 accelerator_t2 或 accelerator_t3 ×1 | plate_steel ×3 |
| machine:cycle_service | 检修班换料包（可选） | machine:cycle_rebuild、machine:cycle_dispatch | 交付 rod_tongs ×1；交付 source_rod_t1 ×2 | circuit ×1 |
| machine:cycle_station | 交付循环分站 | machine:cycle_parallel、machine:cycle_aged、machine:cycle_rebuild | 交付 fuel_salt_processor_t4 ×1；交付 regulator ×1；交付 rod_tongs ×1；交付 source_rod_t1 ×1；交付 salt ×4 | plate_titanium ×2 |
