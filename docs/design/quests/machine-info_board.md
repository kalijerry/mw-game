# 通孔电路板与贴片（machine:info_board）

共 53 个任务。本文件由任务数据生成，不要手改。

| 任务 | 标题 | 前置 | 完成条件 | 奖励 |
| --- | --- | --- | --- | --- |
| machine:info_insulation_layer | 绝缘层 | machine:ti_plate | 持有 insulation_layer ×4 | copper_plate ×2 |
| machine:info_copper_foil | 冷压铜箔 | machine:ti_plate | 持有 copper_foil ×4 | copper_plate ×2 |
| machine:info_via_bit | 微孔钻头 | machine:ti_plate | 持有 via_bit ×4 | wire ×2 |
| machine:info_smd_resistor | 碳膜电阻 | machine:ti_plate | 持有 smd_resistor ×4 | wire ×2 |
| machine:info_smd_choke | 绕线电感 | machine:ti_plate | 持有 smd_choke ×4 | wire ×2 |
| machine:info_smd_diode | 硅二极管 | machine:info_fines_silicon | 持有 smd_diode ×4 | wire ×2 |
| machine:pcb_start | 设立板厂 | machine:ti_plate | 放置 plant_terminal_pcb ×1 | plate_titanium ×2 |
| machine:info_substrate | 绝缘衬底 | machine:info_insulation_layer | 持有 substrate ×4 | copper_plate ×2 |
| machine:info_via_ink | 阻焊油墨 | machine:info_insulation_layer | 持有 via_ink ×4 | powder_resin ×2 |
| machine:info_smd_cap | 叠层电容 | machine:info_insulation_layer、machine:info_copper_foil | 持有 smd_cap ×4 | wire ×2 |
| machine:pcb_air | 防尘排风 | machine:pcb_start | 放置 plant_exhaust ×1；放置 plant_filter_t1 ×2 | plate_titanium ×2 |
| machine:pcb_cabs | 机柜分组 | machine:pcb_start | 放置 plant_loader ×1；放置 plant_control ×1；放置 plant_power ×1 | plate_titanium ×2 |
| machine:pcb_leads | 引线分配 | machine:info_smd_diode、machine:info_smd_choke | 持有 wire ×16；持有 fines_silicon ×4；持有 iron_rod ×1 | plate_titanium ×2 |
| machine:info_pcb_laminate | 双面覆铜板 | machine:info_substrate、machine:info_copper_foil | 持有 pcb_laminate ×4 | wire ×2 |
| machine:info_via_resist | 抗蚀图膜 | machine:info_substrate | 持有 via_resist ×4 | powder_resin ×2 |
| machine:info_discrete_part | 分立元件组 | machine:info_smd_resistor、machine:info_smd_cap、machine:info_smd_choke、machine:info_smd_diode | 持有 discrete_part ×4 | 经验 30 |
| machine:info_smd_tape | 定位料带 | machine:info_substrate、machine:info_via_bit | 持有 smd_tape ×8 | wire ×2 |
| machine:pcb_roll | 压箔机 | machine:pcb_cabs | 放置 pcb_foil_mill_t4 ×1 | copper_plate ×2 |
| machine:info_pcb_drilled | 定位钻孔 | machine:info_pcb_laminate、machine:info_via_bit | 持有 pcb_drilled ×4 | wire ×2 |
| machine:info_smd_part | 编带贴片元件 | machine:info_discrete_part、machine:info_smd_tape | 持有 smd_part ×4 | ingot_tin ×2 |
| machine:pcb_press | 压合工位 | machine:pcb_roll、machine:pcb_air | 放置 pcb_press_t4 ×1 | plate_titanium ×2 |
| machine:info_via_seed | 沉铜底层 | machine:info_pcb_drilled | 持有 via_seed ×4 | copper_plate ×2 |
| machine:pcb_buffer | 铜箔周转 | machine:pcb_press | 持有 copper_foil ×32；持有 plate_resin ×16 | copper_plate ×2 |
| machine:pcb_drill | 钻床免换刀 | machine:pcb_press | 放置 pcb_drill_t4 ×1 | copper_plate ×2 |
| machine:info_via_copper | 孔壁电镀 | machine:info_via_seed | 持有 via_copper ×4 | powder_resin ×2 |
| machine:pcb_bath | 沉铜槽 | machine:pcb_drill | 放置 via_bath ×1 | copper_plate ×2 |
| machine:info_etched_board | 蚀刻板 | machine:info_via_resist、machine:info_via_copper | 持有 etched_board ×4 | wire ×2 |
| machine:pcb_fork | 分箔比例 | machine:pcb_bath | 持有 copper_foil ×18；持有 pcb_drilled ×8 | plate_titanium ×2 |
| machine:pcb_plater | 双槽电镀 | machine:pcb_bath | 放置 via_plater ×2 | plate_titanium ×2 |
| machine:info_pcb_masked | 阻焊开窗 | machine:info_etched_board、machine:info_via_ink | 持有 pcb_masked ×4 | wire ×2 |
| machine:pcb_acid | 酸液支路 | machine:pcb_plater | 放置 via_etch_t4 ×1；放置 port_fluid_in_t1 ×1 | plate_titanium ×2 |
| machine:info_smd_loaded | 贴装板 | machine:info_pcb_masked、machine:info_smd_part | 持有 smd_loaded ×4 | ingot_tin ×2 |
| machine:pcb_trace | 通孔线路 | machine:pcb_acid | 持有 pcb_etched ×4 | powder_resin ×2 |
| machine:pcb_handoff | 半成品协作（可选） | machine:info_pcb_masked、machine:info_smd_part | 交付 pcb_masked ×16；交付 smd_part ×16 | 经验 30 |
| machine:info_smd_warm | 均温板 | machine:info_smd_loaded | 持有 smd_warm ×4 | ingot_tin ×2 |
| machine:info_smd_fault | 虚焊板 | machine:info_smd_loaded | 持有 smd_fault ×4 | 经验 30 |
| machine:pcb_print | 印刷阻焊 | machine:pcb_trace | 放置 pcb_printer_t4 ×1 | plate_titanium ×2 |
| machine:info_smd_hot | 峰温焊板 | machine:info_smd_warm | 持有 smd_hot ×4 | 经验 30 |
| machine:info_smd_stripped | 拆焊底板 | machine:info_smd_fault | 持有 smd_stripped ×4 | wire ×2 |
| machine:pcb_feed | 料带上机 | machine:pcb_print、machine:info_smd_part | 放置 smd_feeder ×1 | ingot_tin ×2 |
| machine:info_pcb_soldered | 冷却焊板 | machine:info_smd_hot | 持有 pcb_soldered ×4 | 经验 30 |
| machine:info_smd_rework | 返修板 | machine:info_smd_stripped、machine:info_discrete_part | 持有 smd_rework ×4 | ingot_tin ×2 |
| machine:pcb_pre | 预热段 | machine:pcb_feed | 放置 smd_preheat ×1 | ingot_tin ×2 |
| machine:pcb_repair | 维修班换料（可选） | machine:info_smd_stripped | 交付 discrete_part ×4；交付 via_bit ×1 | 经验 30 |
| machine:info_smd_panel | 控制面板 | machine:info_pcb_soldered | 持有 smd_panel ×4 | 经验 30 |
| machine:pcb_peak | 熔锡峰温 | machine:pcb_pre | 放置 smd_peak ×1；放置 port_fluid_in_t1 ×1 | plate_titanium ×2 |
| machine:pcb_return | 返修回炉 | machine:info_smd_rework | 持有 smd_rework ×4；持有 smd_warm ×4 | 经验 30 |
| machine:pcb_cool | 焊后冷却 | machine:pcb_peak | 放置 smd_cool ×1 | plate_titanium ×2 |
| machine:pcb_relay | 面板调试（可选） | machine:info_smd_panel、machine:info_scrubber | 交付 smd_panel ×4；交付 scrubber ×4 | 经验 30 |
| machine:pcb_curve | 三段配平 | machine:pcb_cool | 放置 smd_preheat ×1；放置 smd_peak ×2；放置 smd_cool ×1 | 经验 30 |
| machine:pcb_test | 光学验收 | machine:pcb_cool | 放置 pcb_tester_t4 ×1 | 经验 30 |
| machine:pcb_double | 翻面贴装 | machine:pcb_test、machine:chips | 持有 pcb_chipped ×4 | 经验 30 |
| machine:pcb_supply | 整厂常供（可选） | machine:pcb_double、machine:pcb_return | 交付 pcb_soldered ×64；交付 pcb_chipped ×16 | 经验 30 |
