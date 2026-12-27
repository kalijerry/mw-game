# 激光加工与测量（machine:laser_work）

共 17 个任务。本文件由任务数据生成，不要手改。

| 任务 | 标题 | 前置 | 完成条件 | 奖励 |
| --- | --- | --- | --- | --- |
| machine:laser_cutter | 厚板切割台 | machine:laser_first | 放置 laser_cutter ×1 | plate_steel ×16 |
| machine:laser_turn | 让光拐弯 | machine:laser_first | 放置 mirror_gas 或 mirror_crystal 或 mirror_diode ×1 | plate_steel ×2 |
| machine:laser_welder | 薄件焊接台 | machine:laser_first | 放置 laser_welder ×1 | plate_brass ×8 |
| machine:laser_marker | 打标台 | machine:laser_first | 放置 laser_marker ×1 | 玻璃 ×8 |
| machine:laser_fine | 精抛 | machine:optic_polisher | 持有 fine_blank ×8 | polishing_powder ×4 |
| machine:laser_cut_steel | 切一批钢齿轮 | machine:laser_cutter | 交付 gear_steel ×32 | plate_steel ×16 |
| machine:laser_share | 一台喂两台 | machine:laser_turn | 放置 splitter_gas 或 splitter_crystal 或 splitter_diode ×1 | plate_steel ×2 |
| machine:laser_pipe | 焊一批管子 | machine:laser_welder | 交付 pipe ×64 | plate_brass ×16 |
| machine:laser_cards | 刻数据卡 | machine:laser_marker | 交付 data_card ×32 | wire ×16 |
| machine:laser_interf | 干涉仪 | machine:laser_fine、machine:laser_first | 放置 interferometer ×1 | 玻璃 ×4 |
| machine:laser_cut_ti | 切钛齿轮（可选） | machine:laser_cut_steel | 交付 gear_titanium ×16 | plate_titanium ×8 |
| machine:laser_isolate | 隔开振动 | machine:laser_turn | 放置 isolation_pad ×2 | concrete ×8 |
| machine:laser_source_weld | 不用铂的激光源（可选） | machine:laser_welder、machine:optic_chip | 持有 laser_source ×8 | ingot_silver ×2 |
| machine:laser_check | 检面形 | machine:laser_interf | 持有 checked_flat ×8 | fine_blank ×8 |
| machine:laser_scrap | 镜片回炉（可选） | machine:laser_check | 交付 lens_scrap ×8 | optical_blank ×4 |
| machine:laser_objective | 光刻镜组 | machine:laser_check、machine:optic_ar | 持有 litho_objective ×1 | plate_titanium ×4 |
| machine:laser_stepper | 省钨的光刻机（可选） | machine:laser_objective | 持有 wafer_stepper_t6 ×1 | circuit ×1 |
