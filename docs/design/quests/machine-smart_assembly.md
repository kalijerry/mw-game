# 装配线总装（machine:smart_assembly）

共 48 个任务。本文件由任务数据生成，不要手改。

| 任务 | 标题 | 前置 | 完成条件 | 奖励 |
| --- | --- | --- | --- | --- |
| machine:bench_hub | 传动轮毂 | machine:drive_t6 | 持有 bench_hub ×8 | plate_steel ×2 |
| machine:bench_coil | 耐热绕组 | machine:w_filament | 持有 bench_coil ×8 | wire ×2 |
| machine:bench_probe | 触针 | machine:w_filament | 持有 bench_probe ×8 | circuit ×2 |
| machine:bench_bus | 分支母排 | machine:control_board_t6 | 持有 bench_bus ×8 | wire ×2 |
| machine:bench_start | 分设工位 | machine:casing_t6 | 放置 assembler_t6 ×2；放置 assembly_line_controller_t6 ×1 | plate_steel ×2 |
| machine:bench_rail | 磨削导轨 | machine:w_spent、machine:bench_start | 持有 bench_rail ×8 | plate_steel ×2 |
| machine:bench_frame | 定位底架 | machine:bench_start | 持有 bench_frame ×8 | plate_steel ×2 |
| machine:bench_box | 减速箱 | machine:bench_hub | 持有 bench_box ×8 | plate_steel ×2 |
| machine:bench_rotor | 励磁转子 | machine:bench_coil、machine:drive_t6 | 持有 bench_rotor ×8 | plate_steel ×2 |
| machine:bench_link | 弹性联轴器 | machine:bench_hub | 持有 bench_link ×8 | wire ×2 |
| machine:bench_bridge | 测量电桥 | machine:bench_probe | 持有 bench_bridge ×8 | copper_plate ×2 |
| machine:bench_sink | 叠片散热器 | machine:bench_bus | 持有 bench_sink ×8 | copper_plate ×2 |
| machine:bench_split | 绕线分配 | machine:bench_coil、machine:bench_probe | 持有 w_filament ×24；持有 wire ×8；持有 rod_tungsten ×2 | wire ×2 |
| machine:bench_gauge | 初检工位 | machine:bench_start、machine:pack_terminal | 放置 line_casing_t5 ×1；放置 plant_control ×1；放置 plant_power ×1 | circuit ×2 |
| machine:bench_stop | 限位挡块 | machine:bench_frame | 持有 bench_stop ×8 | plate_steel ×2 |
| machine:bench_panel | 反馈控制盘 | machine:bench_bridge、machine:bench_bus | 持有 bench_panel ×8 | copper_plate ×2 |
| machine:bench_guard | 隔离罩 | machine:bench_sink | 持有 bench_guard ×8 | copper_plate ×2 |
| machine:bench_harness | 快接线束 | machine:bench_bus、machine:bench_link | 持有 bench_harness ×8 | wire ×2 |
| machine:bench_slide_pair | 滑座并机 | machine:bench_frame、machine:bench_rail | 放置 assembler_t6 ×2；持有 bench_frame ×8；持有 bench_rail ×16 | plate_steel ×2 |
| machine:bench_slow | 减速箱扩线 | machine:bench_box | 放置 assembler_t6 ×1；持有 bench_hub ×16；持有 gear_steel ×32 | plate_steel ×2 |
| machine:bench_preload | 联轴齐套 | machine:bench_link、machine:bench_rotor、machine:bench_box | 持有 bench_box ×8；持有 bench_link ×8；持有 bench_rotor ×8 | plate_steel ×2 |
| machine:bench_copper | 铜料分仓 | machine:bench_sink、machine:bench_bus | 持有 copper_plate ×24；持有 wire ×16；持有 bench_guard ×8 | copper_plate ×2 |
| machine:bench_clean | 精检工位 | machine:bench_gauge | 放置 line_casing_t6 ×1；放置 plant_filter_t3 ×1 | circuit ×2 |
| machine:bench_slide | 双轨滑座 | machine:bench_slide_pair | 持有 bench_slide ×4 | plate_steel ×2 |
| machine:bench_axis | 进给轴组 | machine:bench_preload | 持有 bench_axis ×8 | plate_steel ×2 |
| machine:bench_case | 通风机箱 | machine:bench_guard、machine:bench_sink | 持有 bench_case ×8 | copper_plate ×2 |
| machine:bench_spares | 检修备件包（可选） | machine:bench_probe、machine:bench_harness | 交付 bench_harness ×2；交付 bench_probe ×2 | 经验 30 |
| machine:bench_bed | 限位床身 | machine:bench_stop、machine:bench_slide | 持有 bench_bed ×8 | plate_steel ×2 |
| machine:bench_electrics | 电控分装 | machine:bench_case、machine:bench_panel | 持有 bench_electrics ×8 | copper_plate ×2 |
| machine:bench_jig | 合装定位具 | machine:bench_slide | 持有 bench_jig ×8 | plate_steel ×2 |
| machine:bench_mechanics | 机械分装 | machine:bench_bed、machine:bench_axis | 持有 bench_mechanics ×8 | plate_steel ×2 |
| machine:bench_cut | 导轨备货 | machine:bench_rail、machine:bench_jig | 持有 bench_rail ×20；持有 w_insert ×12 | plate_steel ×2 |
| machine:bench_pending | 总装待检件 | machine:bench_electrics、machine:bench_mechanics、machine:bench_jig、machine:bench_harness、machine:bench_start | 持有 bench_pending ×8 | 经验 30 |
| machine:bench_exchange | 分厂交接（可选） | machine:bench_electrics、machine:bench_mechanics | 交付 bench_electrics ×8；交付 bench_mechanics ×8 | 经验 30 |
| machine:bench_pass | 合格进给总成 | machine:bench_pending、machine:bench_gauge | 持有 bench_pass ×6 | circuit ×2 |
| machine:bench_reject | 偏差件 | machine:bench_pending | 持有 bench_reject ×1 | circuit ×2 |
| machine:bench_sync | 总装入口缓存 | machine:bench_pending | 持有 bench_electrics ×16；持有 bench_mechanics ×16；持有 bench_jig ×16；持有 bench_harness ×16 | 经验 30 |
| machine:bench_open | 拆检机芯 | machine:bench_reject | 持有 bench_open ×1 | circuit ×2 |
| machine:bench_bank | 同步进给组 | machine:bench_pass | 持有 bench_bank ×1 | copper_plate ×2 |
| machine:bench_out | 合格件直供（可选） | machine:bench_pass | 交付 bench_pass ×16 | 经验 30 |
| machine:bench_fixed | 校准机芯 | machine:bench_open、machine:bench_probe | 持有 bench_fixed ×1 | plate_steel ×2 |
| machine:bench_rack | 双组加工架 | machine:bench_bank、machine:bench_frame | 持有 bench_rack ×1 | 经验 30 |
| machine:bench_salvage | 停线抢修（可选） | machine:bench_open、machine:bench_spares | 交付 bench_open ×4；交付 bench_probe ×4 | 经验 30 |
| machine:bench_parts | 单组替换（可选） | machine:bench_bank | 交付 bench_bank ×1；交付 bench_harness ×4 | 经验 30 |
| machine:bench_reseal | 复封件 | machine:bench_fixed、machine:bench_harness | 持有 bench_reseal ×1 | circuit ×2 |
| machine:bench_ship | 整架交付 | machine:bench_rack、machine:bench_clean | 交付 bench_rack ×1；交付 bench_probe ×2；交付 bench_harness ×2 | 经验 30 |
| machine:bench_recheck | 返工回流 | machine:bench_reseal | 持有 bench_reseal ×2；持有 bench_pending ×6 | 经验 30 |
| machine:bench_supply | 车间常供（可选） | machine:bench_ship、machine:bench_recheck | 交付 bench_rack ×8；交付 bench_bank ×2 | 经验 30 |
