# 信号与运行图（machine:rail_signal）

共 15 个任务。本文件由任务数据生成，不要手改。

| 任务 | 标题 | 前置 | 完成条件 | 奖励 |
| --- | --- | --- | --- | --- |
| machine:rail_first | 闭塞信号机 |  | 放置 rail_signal ×2 | iron_plate ×8 |
| machine:rail_siding | 会让站 | machine:rail_first | 放置 rail_siding ×8 | 砾石 ×32 |
| machine:rail_timetable | 第一班正点 | machine:rail_siding | rail:on_time ×1 | plate_brass ×8 |
| machine:rail_full_load | 装满才走 | machine:rail_first | rail:full ×5 | iron_plate ×16 |
| machine:rail_blocks | 分区加密 | machine:rail_siding | 放置 rail_signal ×16 | rail_signal ×4 |
| machine:rail_meet | 会让 | machine:rail_siding | rail:meet ×1 | 砾石 ×32 |
| machine:rail_timetable_many | 准点运行 | machine:rail_timetable | rail:on_time ×30 | gear_brass ×8 |
| machine:rail_heavy | 重载列车 | machine:rail_full_load | rail:heavy ×3 | plate_steel ×16 |
| machine:rail_network | 三条线路 | machine:rail_blocks | 放置 rail_station ×6 | plate_brass ×16 |
| machine:rail_double | 复线 | machine:rail_blocks | 放置 rail_track ×1024 | rail_track ×128 |
| machine:rail_streak | 连续五班 | machine:rail_timetable_many | rail:streak ×2 | circuit ×2 |
| machine:rail_meet_many | 繁忙单线 | machine:rail_meet | rail:meet ×40 | rail_siding ×8 |
| machine:rail_busy | 三车同线网 | machine:rail_network | rail:busy ×1 | rail_signal ×8 |
| machine:rail_express | 优先线路 | machine:rail_network | rail:express ×5 | plate_brass ×16 |
| machine:rail_fast | 高频班次 | machine:rail_streak | rail:fast ×10 | circuit ×4 |
