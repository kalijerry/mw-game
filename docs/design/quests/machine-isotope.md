# 靶件与热室（machine:isotope）

共 11 个任务。本文件由任务数据生成，不要手改。

| 任务 | 标题 | 前置 | 完成条件 | 奖励 |
| --- | --- | --- | --- | --- |
| machine:iso_hall | 开同位素车间 |  | 放置 plant_terminal_isotope ×1 | plate_lead ×8 |
| machine:iso_press | 装长寿命靶件 | machine:iso_hall | 放置 iso_target_press ×1；交付 iso_target ×16 | powder_cobalt ×4 |
| machine:iso_beam | 束流台打一件示踪靶 | machine:iso_hall | 放置 iso_beam_target ×1；交付 iso_hot_tracer ×4 | salt ×8 |
| machine:iso_core | 进堆照孔道 | machine:iso_press | 放置 iso_core_channel ×1；交付 iso_hot ×16 | plate_steel ×8 |
| machine:iso_rush | 不冷却直接拆 | machine:iso_beam | 放置 iso_hot_cell_heavy ×1；交付 tracer_vial ×2 | plate_lead ×4 |
| machine:iso_pool | 下水池冷却 | machine:iso_core | 放置 iso_pool ×1；交付 iso_cooled ×16 | plate_lead ×4 |
| machine:iso_leak | 用示踪剂查漏 | machine:iso_rush | 持有 fluid_pipe_t5 ×24 | plate_titanium ×4 |
| machine:iso_cell | 在热室里切开 | machine:iso_pool | 放置 iso_hot_cell ×1；放置 iso_manipulator ×1；交付 iso_raw_gauge ×4 | plate_titanium ×4 |
| machine:iso_heat | 分装一只热源 | machine:iso_cell | 放置 iso_dispenser ×1；交付 iso_heat_source ×2 | decay_pellet ×4 |
| machine:iso_gauge | 分装射线源 | machine:iso_cell | 交付 ndt_source ×2 | control_board_t5 ×2 |
| machine:iso_level | 用射线源做感知头 | machine:iso_gauge | 持有 sensor_head ×8 | plate_titanium ×4 |
