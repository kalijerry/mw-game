# 工业研究（machine:industry_research）

共 44 个任务。本文件由任务数据生成，不要手改。

| 任务 | 标题 | 前置 | 完成条件 | 奖励 |
| --- | --- | --- | --- | --- |
| machine:ir_rack | 算力机柜 |  | 放置 compute_rack ×1 | 经验 50；circuit ×8 |
| machine:ir_bench5 | 五档研究台 | machine:ir_rack | 放置 research_bench_t5 ×1 | 经验 50；plate_titanium ×8 |
| machine:ir_room | 研究用机房 | machine:ir_rack | 放置 server_room_controller_t5 ×1 | 经验 50；cable_t1 ×16 |
| machine:ir_sample | 第一份样品 | machine:ir_bench5 | 持有 plate_titanium ×1 | 经验 50；powder_titanium ×16 |
| machine:ir_choose | 先研究哪条 | machine:ir_sample、machine:ir_room | 确认 | 经验 50；circuit ×8 |
| machine:ir_p_plate | 粉末直接压板 | machine:ir_choose | 持有 plate_stainless ×8 | 经验 50；powder_stainless ×16 |
| machine:ir_p_melt | 不锈钢快炼 | machine:ir_choose | 持有 ingot_stainless ×10 | 经验 50；ingot_nickel ×16 |
| machine:ir_board_lab | 控制板的芯片 | machine:ir_choose | 持有 ic_g2 ×8 | 经验 50；wire_electrum ×16 |
| machine:ir_p_amber | 琥珀金直拉丝 | machine:ir_choose | 持有 wire_electrum ×16 | 经验 50；ingot_electrum ×16 |
| machine:ir_p_solar | 薄切电池片 | machine:ir_choose | 持有 solar_crystal_slice ×16 | 经验 50；boule_silicon ×4 |
| machine:ir_bench6 | 六档研究台 | machine:ir_choose | 放置 research_bench_t6 ×1 | 经验 50；powder_tungsten ×8 |
| machine:ir_l_ss | 不锈钢型材线 | machine:ir_p_plate | 交付 rod_stainless ×64 | 经验 200；cable_t1 ×32 |
| machine:ir_p_wire | 整锭拉丝 | machine:ir_p_plate | 持有 wire_titanium ×16 | 经验 50；ingot_titanium ×16 |
| machine:ir_p_slag | 炉渣回铬 | machine:ir_p_melt | 持有 ingot_chromium ×4 | 经验 50；ingot_nickel ×8 |
| machine:ir_l_board | 控制板供料线 | machine:ir_board_lab、machine:ir_p_amber | 交付 control_board_t5 ×48 | 经验 200；plate_titanium ×32 |
| machine:ir_l_solar | 轻量光伏扩建 | machine:ir_p_solar、machine:ir_l_ss | 交付 solar_panel_t5 ×16 | 经验 200 |
| machine:ir_sample6 | 钨层样品 | machine:ir_bench6 | 持有 plate_tungsten ×1 | 经验 50；ingot_tungsten ×8 |
| machine:ir_l_rack | 机柜扩列 | machine:ir_l_ss | 交付 compute_rack ×12 | 经验 200 |
| machine:ir_p_rod | 粉末挤杆 | machine:ir_p_wire | 持有 rod_titanium ×16 | 经验 50；powder_titanium ×16 |
| machine:ir_l_melt | 合金闭环 | machine:ir_p_slag | 交付 ingot_stainless ×128 | 经验 200；ingot_chromium ×16 |
| machine:ir_p_gold | 尾砂回金 | machine:ir_p_slag | 持有 ingot_gold ×4 | 经验 50；wire_electrum ×8 |
| machine:ir_l_cable | 金芯电缆线 | machine:ir_l_board | 交付 cable_t5 ×16 | 经验 200；circuit ×32 |
| machine:ir_l_w | 钨型材线 | machine:ir_sample6 | 交付 gear_tungsten ×48 | 经验 200；powder_tungsten ×32 |
| machine:ir_bench7 | 铂粉备料 | machine:ir_sample6 | 持有 powder_platinum ×64 | 经验 50；circuit ×16 |
| machine:ir_l_cell | 储能阵列线 | machine:ir_l_ss | 交付 array_cell_t5 ×8 | 经验 200 |
| machine:ir_p_gear | 叠板齿轮 | machine:ir_p_rod | 持有 gear_titanium ×4 | 经验 50；plate_titanium ×16 |
| machine:ir_l_fuel | 燃料组件线 | machine:ir_l_melt | 交付 fission_fuel_rod ×16 | 经验 200 |
| machine:ir_p_fuel | 冷却棒高回收 | machine:ir_p_gold、machine:ir_bench6 | 持有 rod_uranium ×14 | 经验 50；plate_stainless ×16 |
| machine:ir_l_bus6 | 母线与中继省钨 | machine:ir_l_w | 交付 busbar_relay_t6 ×4 | 经验 200 |
| machine:ir_l_cable6 | 钨芯电缆线 | machine:ir_l_w、machine:ir_l_cable | 交付 cable_t6 ×16 | 经验 200 |
| machine:ir_l_ctrl6 | 厂房控制器省钨 | machine:ir_l_w | 交付 chem_controller_t6 ×2 | 经验 200 |
| machine:ir_sample7 | 铂层样品 | machine:ir_bench7 | 持有 plate_platinum ×1 | 经验 50；powder_platinum ×8 |
| machine:ir_l_station | 母线端站线 | machine:ir_l_cell | 交付 busbar_terminal_t5 ×4 | 经验 200 |
| machine:ir_p_tube | 卷板成管 | machine:ir_p_gear、machine:ir_bench6 | 持有 tube_titanium ×4 | 经验 50；plate_titanium ×8 |
| machine:ir_f_lab | 研究园区 | machine:ir_l_rack、machine:ir_bench6 | 放置 server_room_controller_t5 ×4；放置 compute_rack ×16 | 经验 600 |
| machine:ir_l_pt | 铂型材线 | machine:ir_sample7 | 交付 gear_platinum ×32 | 经验 200；powder_platinum ×16 |
| machine:ir_l_ti | 钛型材线 | machine:ir_p_gear | 交付 gear_titanium ×64 | 经验 200；circuit ×16 |
| machine:ir_f_w | 钨材厂 | machine:ir_l_cable6、machine:ir_l_bus6 | 交付 plate_tungsten ×256；交付 cable_t6 ×32 | 经验 600 |
| machine:ir_l_cable7 | 铂线供料线 | machine:ir_l_pt、machine:ir_l_cable6 | 交付 wire_platinum ×128 | 经验 200 |
| machine:ir_l_act7 | 铂执行件线 | machine:ir_l_pt | 交付 actuator_t7 ×32 | 经验 200 |
| machine:ir_l_act | 省料执行件线 | machine:ir_l_ti | 交付 actuator_t5 ×32 | 经验 200；rod_titanium ×32 |
| machine:ir_f_pt | 铂材厂 | machine:ir_l_cable7、machine:ir_l_act7 | 交付 plate_platinum ×128；交付 actuator_t7 ×64 | 经验 600 |
| machine:ir_f_ti | 钛材分厂 | machine:ir_l_ti、machine:ir_l_act | 交付 plate_titanium ×256；交付 rod_titanium ×256 | 经验 600 |
| machine:ir_f_top | 超越装备厂 | machine:ir_f_pt | 交付 assembly_line_controller_t7 ×2；交付 component_line_controller_t7 ×2 | 经验 600 |
