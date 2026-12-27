# 晶圆、封装与主板（machine:info_chips）

共 26 个任务。本文件由任务数据生成，不要手改。

| 任务 | 标题 | 前置 | 完成条件 | 奖励 |
| --- | --- | --- | --- | --- |
| machine:fab_terminal | 晶圆厂立项 | machine:ti_plate | 放置 plant_terminal_wafer ×1 | plate_titanium ×8 |
| machine:fab_clean | 洁净围护 | machine:fab_terminal | 放置 cleanroom_wall ×32；放置 plant_filter_t2 或 plant_filter_t3 ×4 | 玻璃 ×32 |
| machine:saw | 切片 | machine:boule、machine:fab_terminal | 放置 wafer_saw_t5 ×1 | boule_silicon ×2 |
| machine:fab_utilities | 厂房配套 | machine:fab_terminal | 放置 plant_exhaust ×2；放置 plant_control ×4；放置 plant_power ×4 | cable ×16 |
| machine:cleaner | 清洗 | machine:saw | 放置 wafer_cleaner_t5 ×1 | wafer_blank ×4 |
| machine:fab_entry | 洁净门与灯板 | machine:fab_clean | 放置 cleanroom_door ×1；放置 cleanroom_ceiling ×16 | 玻璃 ×16 |
| machine:implant | 掺杂 | machine:cleaner | 放置 wafer_implanter_t5 ×1 | wafer_clean ×4 |
| machine:air_shower | 风淋门（可选） | machine:fab_entry | 放置 air_shower ×1 | 玻璃 ×8 |
| machine:water_loop | 纯水供给 | machine:cleaner | 放置 water_pump_t1 或 water_pump_t2 或 water_pump_t3 或 water_pump_t4 ×1；放置 still_t1 ×1 | pipe ×16 |
| machine:coater | 镀膜 | machine:implant | 放置 film_coater_t5 ×1 | wafer_doped ×4 |
| machine:mask_writer | 掩模直写机 | machine:coater | 放置 mask_writer_t5 ×1 | mask_blank ×4 |
| machine:stepper | 光刻机 | machine:coater、machine:photomask | 放置 wafer_stepper_t5 ×1 | wafer_filmed ×4 |
| machine:photomask | 第一块掩模版 | machine:mask_writer | 持有 photomask ×4 | powder_chromium ×8 |
| machine:yellow | 黄光区 | machine:stepper | 放置 yellowroom_ceiling ×8；放置 yellowroom_wall ×16 | 玻璃 ×16 |
| machine:exposed | 曝光片 | machine:stepper | 持有 wafer_g2 ×8 | wafer_filmed ×4 |
| machine:etch | 刻蚀机 | machine:exposed | 放置 wafer_etcher_t5 ×1 | wafer_g2 ×4 |
| machine:die | 裸片 | machine:etch | 持有 chip_g2 ×32 | wafer_g2 ×2 |
| machine:pack_terminal | 封装厂立项 | machine:die | 放置 plant_terminal_pack ×1 | lead_frame ×16 |
| machine:frame | 冲引线框 | machine:pack_terminal | 放置 frame_stamper_t5 ×1 | copper_plate ×8 |
| machine:bond | 贴片与键合 | machine:frame | 放置 die_bonder_t5 ×1；放置 wire_bonder_t5 ×1 | lead_frame ×8 |
| machine:mold | 塑封与测试 | machine:bond | 放置 mold_press_t5 ×1；放置 trim_tester_t5 ×1 | 细沙 ×16 |
| machine:chips | 成品芯片 | machine:mold | 持有 ic_g2 ×64 | ic_g2 ×4 |
| machine:mounter | 芯片贴装机 | machine:chips | 放置 pcb_mounter_t5 ×1 | ic_g2 ×8 |
| machine:wafer_buffer | 曝光片缓冲 | machine:die、machine:chips | 持有 wafer_g2 ×64 | wafer_filmed ×8 |
| machine:chip_order | 芯片验收 | machine:chips | 交付 ic_g2 ×256 | plate_titanium ×16 |
| machine:tester | 飞针测试 | machine:mounter | 放置 pcb_tester_t5 ×1 | ic_g2 ×8 |
