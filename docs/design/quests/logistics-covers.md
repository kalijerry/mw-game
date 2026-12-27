# 机器面件（logistics:covers）

共 12 个任务。本文件由任务数据生成，不要手改。

| 任务 | 标题 | 前置 | 完成条件 | 奖励 |
| --- | --- | --- | --- | --- |
| logistics:faces_pair | 隔面接货 | logistics:pipes_push | 放置 储物箱 ×2；持有 cover_push_t0 ×1 | 玻璃 ×2 |
| logistics:faces_pump | 紧邻储罐 | logistics:pipes_pump | 放置 tank ×2；持有 cover_pump_t0 ×1 | wire ×2 |
| logistics:faces_read | 留一面看数 | logistics:faces_pair | 合成 cover_readout ×1；持有 储物箱 ×1 | plate_aluminum ×2 |
| logistics:faces_dose | 整批喂料 | logistics:faces_pair | 合成 cover_meter ×1；持有 铜矿 ×4 | wire ×2 |
| logistics:faces_probe | 一滴也能检出 | logistics:faces_pump | 合成 cover_signal ×1；持有 tank ×1 | iron_rod ×2 |
| logistics:faces_keep | 留出维修料 | logistics:faces_read、logistics:faces_dose | 持有 铁锭 ×16；持有 cover_meter ×1 | iron_rod ×2 |
| logistics:faces_top | 按缺口补货 | logistics:faces_dose | 放置 chest_iron ×2；持有 cover_meter ×2 | plate_aluminum ×2 |
| logistics:faces_stock | 存够再放行 | logistics:faces_probe、logistics:faces_dose | 持有 cover_push_t0 ×1；持有 cover_switch ×1；持有 cover_signal ×1 | 玻璃 ×2 |
| logistics:faces_space | 给来液留位置 | logistics:faces_probe | 合成 cover_switch ×1；持有 cover_pump_t0 ×1 | plate_aluminum ×2 |
| logistics:faces_line | 进出分面 | logistics:faces_top、logistics:faces_keep | 放置 crusher ×1；持有 cover_push_t0 ×2；持有 cover_readout ×1 | wire ×2 |
| logistics:faces_watch | 液位报警 | logistics:faces_space | 放置 alarm_lamp ×1；持有 cover_signal ×1 | plate_aluminum ×2 |
| logistics:faces_six | 六面的取舍 | logistics:faces_stock、logistics:faces_line、logistics:faces_watch | 持有 cover_push_t0 ×2；持有 cover_meter ×1；持有 cover_signal ×1；持有 cover_switch ×1；持有 cover_readout ×1 | circuit ×2 |
