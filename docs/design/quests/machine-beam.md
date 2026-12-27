# 束流装置（machine:beam）

共 17 个任务。本文件由任务数据生成，不要手改。

| 任务 | 标题 | 前置 | 完成条件 | 奖励 |
| --- | --- | --- | --- | --- |
| machine:beam_hall | 束流大厅 |  | 放置 plant_terminal_beam ×1 | plate_steel ×32 |
| machine:beam_source | 质子源 | machine:beam_hall | 放置 beam_source_proton ×1 | plate_steel ×16 |
| machine:beam_pipes | 铺管道 | machine:beam_source | 放置 beam_pipe ×8 | plate_steel ×32 |
| machine:beam_cavity | 加速腔 | machine:beam_pipes | 放置 beam_cavity ×2 | ic_g3 ×8 |
| machine:beam_bend | 弯转磁铁 | machine:beam_quad | 放置 beam_bend_t1 ×4 | plate_steel ×64 |
| machine:beam_quad | 聚焦间距 | machine:beam_cavity | 放置 beam_quad ×2 | ic_g3 ×8 |
| machine:beam_electron | 电子枪 | machine:beam_bend | 放置 beam_source_electron ×1 | control_board_t5 ×4 |
| machine:beam_implanter | 离子注入 | machine:beam_quad | 放置 beam_implanter ×1 | wafer_clean ×32 |
| machine:beam_strong | 更强的磁铁 | machine:beam_electron | 放置 beam_bend_t2 ×4 | control_board_t5 ×8 |
| machine:beam_isotope | 同位素靶站 | machine:beam_junction | 放置 beam_isotope ×1 | plate_steel ×64 |
| machine:beam_doped | 第一批掺杂片 | machine:beam_implanter | 持有 wafer_doped ×32 | wafer_clean ×32 |
| machine:beam_litho | 同步光曝光 | machine:beam_strong | 放置 beam_lithography ×1 | photomask ×4 |
| machine:beam_pellets | 活化芯块 | machine:beam_isotope | 交付 decay_pellet ×16 | ic_g3 ×16 |
| machine:beam_junction | 束流分时 | machine:beam_doped | 放置 beam_junction ×1 | control_board_t5 ×4 |
| machine:beam_fine | 细一代的晶圆 | machine:beam_litho | 持有 wafer_g4 ×16 | wafer_filmed ×16 |
| machine:beam_radiography | 中子照相 | machine:beam_strong、machine:beam_isotope | 放置 beam_radiography ×1 | cast_blade ×16 |
| machine:beam_blades | 照过的叶片 | machine:beam_radiography | 交付 turbine_blade ×32 | superalloy_ingot ×8 |
