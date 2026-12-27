# 线路与车辆（machine:rail_line）

共 13 个任务。本文件由任务数据生成，不要手改。

| 任务 | 标题 | 前置 | 完成条件 | 奖励 |
| --- | --- | --- | --- | --- |
| machine:rail_first_track | 铺标准轨 |  | 放置 rail_track ×32 | 木板 ×16 |
| machine:rail_station | 两座车站 | machine:rail_first_track | 放置 rail_station ×2 | iron_plate ×8 |
| machine:rail_ballast | 铺道砟 | machine:rail_first_track | 放置 砾石 ×128 | 岩石 ×32 |
| machine:rail_steam | 蒸汽机车 | machine:rail_station | 持有 rail_loco_steam ×1 | 煤块 ×32 |
| machine:rail_bulk_wagon | 三节敞车 | machine:rail_station | 持有 rail_wagon_bulk ×3 | iron_plate ×16 |
| machine:rail_first_trip | 第一趟货 | machine:rail_steam、machine:rail_bulk_wagon | rail:trip/steam ×1 | 砾石 ×32 |
| machine:rail_long_line | 长线路 | machine:rail_first_trip、machine:rail_ballast | 放置 rail_track ×256 | rail_track ×64 |
| machine:rail_diesel | 内燃机车 | machine:rail_first_trip | 持有 rail_loco_diesel ×1 | pipe ×16 |
| machine:rail_catenary | 架接触网 | machine:rail_long_line | 放置 rail_catenary ×128 | copper_plate ×16 |
| machine:rail_diesel_trip | 内燃牵引 | machine:rail_diesel | rail:trip/diesel ×1 | plate_steel ×8 |
| machine:rail_substation | 牵引变电所 | machine:rail_catenary | 放置 rail_substation ×2 | cable_t1 ×16 |
| machine:rail_electric | 电力机车 | machine:rail_substation | 持有 rail_loco_electric ×1 | circuit ×4 |
| machine:rail_electric_trip | 电气化干线 | machine:rail_electric、machine:rail_diesel_trip | rail:trip/electric ×1 | plate_steel ×16 |
