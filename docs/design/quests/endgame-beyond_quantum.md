# 量子处理器（endgame:beyond_quantum）

共 36 个任务。本文件由任务数据生成，不要手改。

| 任务 | 标题 | 前置 | 完成条件 | 奖励 |
| --- | --- | --- | --- | --- |
| endgame:qu_substrate | 超纯衬底 | machine:beam_fine、machine:peroxide | 机器产出 quantum_substrate ×16 | foil_aluminum ×16 |
| endgame:qu_film | 超导薄膜 | endgame:qu_substrate | 机器产出 film_wafer ×16 | foil_aluminum ×16 |
| endgame:qu_helium3 | 氦三 | endgame:sh_shell | 机器产出 helium3_charge ×4 | ampoule_shell ×4 |
| endgame:qu_junction | 微结 | endgame:qu_film | 机器产出 junction_wafer ×8 | wire_gold ×16 |
| endgame:qu_carrier | 芯片载板 | endgame:qu_substrate | 持有 chip_carrier ×16 | ceramic_substrate ×8 |
| endgame:qu_stage | 稀释制冷级 | endgame:qu_helium3、machine:rs_film | 放置 dilution_stage ×4 | tube_copper ×16 |
| endgame:qu_die | 划片 | endgame:qu_junction、endgame:qu_carrier | 机器产出 qubit_die ×32 | chip_carrier ×8 |
| endgame:qu_harness | 低温控制线束 | endgame:qu_carrier、machine:rs_film | 持有 control_harness ×4 | tube_aluminum ×16 |
| endgame:qu_mount | 芯片座 | endgame:qu_stage | 放置 chip_mount ×1 | wire_gold ×16 |
| endgame:qu_pair | 冷筛配对 | endgame:qu_die、machine:ar_helium、machine:ar_liquid_n | 机器产出 qubit_pair ×2 | wire_gold ×16 |
| endgame:qu_cabinet | 量子控制柜 | endgame:qu_mount、machine:chiller_water、machine:cold_pipe_lagged | 放置 quantum_cabinet ×1 | cold_pipe_lagged ×16 |
| endgame:qu_tape | 题带 | endgame:qu_cabinet | 持有 problem_tape ×8 | film_polyethylene ×16 |
| endgame:qu_chips_full | 备齐一座塔的芯片 | endgame:qu_pair | 机器产出 qubit_pair ×24 | wire_gold ×32 |
| endgame:qu_sensor | 落单的也有用 | endgame:qu_pair | 机器产出 quantum_sensor ×4 | control_board_t6 ×2 |
| endgame:qu_first | 第一道题 | endgame:qu_pair、endgame:qu_cabinet、endgame:qu_harness、endgame:qu_tape | quantum:ratio ×1 | problem_tape ×4；chip_carrier ×4 |
| endgame:qu_mux | 复用控制线 | endgame:qu_first、endgame:qu_sensor | 机器产出 control_harness_mux ×4 | control_harness ×2 |
| endgame:qu_sensor_board | 传感器校准控制板 | endgame:qu_sensor、endgame:control_t7 | 交付 quantum_sensor ×2；机器产出 control_board_t7 ×16 | wire_platinum ×32 |
| endgame:qu_calibrate | 越跑越偏 | endgame:qu_first | quantum:calibrated ×6 | problem_tape ×8 |
| endgame:qu_shield | 电磁屏蔽板 | endgame:qu_first | 放置 mu_panel ×4 | plate_nickel ×16 |
| endgame:qu_distance | 纠错距离 | endgame:qu_first、endgame:supply_first | quantum:route ×1 | problem_tape ×4 |
| endgame:qu_schedule | 全厂排产 | endgame:qu_distance、endgame:works_split | quantum:schedule ×1 | control_harness ×2 |
| endgame:qu_annealer | 专用求解柜 | endgame:qu_first、endgame:qu_sensor | 放置 quantum_annealer ×1 | qubit_odd ×4 |
| endgame:qu_sensor_supply | 传感器常供 | endgame:qu_sensor_board | 交付 quantum_sensor ×8 | control_board_t7 ×2；wire_gold ×32 |
| endgame:qu_card_target | 照卡溅射厚靶 | endgame:qu_first、endgame:sh_thick | 交付 ratio_card ×1；机器产出 heavy_target_thick ×4 | target_backing ×4 |
| endgame:qu_route_line | 趁航线还有效 | endgame:qu_distance | quantum:route ×4；supply:landed ×32 | problem_tape ×8 |
| endgame:qu_two_orders | 两张总单一起做 | endgame:qu_schedule | quantum:schedule ×4；works:order_done ×16 | problem_tape ×8 |
| endgame:qu_special | 只解一类题 | endgame:qu_annealer | quantum:special ×1 | problem_tape ×8 |
| endgame:qu_card_casing | 照卡熔机壳 | endgame:qu_card_target、endgame:casing_t7 | 交付 ratio_card ×3；机器产出 casing_t7 ×8 | stellar_particle ×4 |
| endgame:qu_card_alloy | 照卡熔合金 | endgame:qu_card_target、endgame:sh_alloy | 交付 ratio_card ×2；机器产出 superheavy_alloy_ingot ×12 | ingot_tungsten ×16 |
| endgame:qu_whole | 一段算完 | endgame:qu_schedule、endgame:qu_mux、endgame:qu_shield、endgame:qu_chips_full | quantum:whole ×1 | qubit_pair ×2 |
| endgame:qu_topic | 研究课题 | endgame:qu_distance、machine:ir_rack | quantum:topic ×1 | problem_tape ×4 |
| endgame:qu_special_run | 腾出通用机 | endgame:qu_special、endgame:qu_schedule | quantum:special ×8 | helium3_charge ×1；problem_tape ×8 |
| endgame:qu_card_supply | 配比卡常供 | endgame:qu_card_alloy、endgame:qu_card_casing | 交付 ratio_card ×8 | problem_tape ×8；wire_platinum ×16 |
| endgame:qu_share | 机时怎么分 | endgame:qu_whole、endgame:qu_card_target、endgame:qu_route_line、endgame:qu_two_orders | quantum:ratio ×6；quantum:route ×6；quantum:schedule ×6 | qubit_pair ×2；helium3_charge ×1 |
| endgame:qu_topic_run | 课题连着算 | endgame:qu_topic、endgame:qu_whole | quantum:topic ×8 | qubit_pair ×1；problem_tape ×8 |
| endgame:qu_daily | 量子机日常 | endgame:qu_share | quantum:route ×2；quantum:schedule ×2 | problem_tape ×8；wire_gold ×32 |
