# 天线与波导（machine:antennas）

共 7 个任务。本文件由任务数据生成，不要手改。

| 任务 | 标题 | 前置 | 完成条件 | 奖励 |
| --- | --- | --- | --- | --- |
| machine:ant_waveguide | 弯波导 |  | 持有 waveguide ×8 | plate_brass ×4 |
| machine:ant_bench | 射频调试台 |  | 放置 rf_bench ×1 | plate_aluminum ×4 |
| machine:ant_low | 低频鞭状天线 | machine:gaas_module | 放置 antenna_low ×1 | wire ×8 |
| machine:ant_mid | 中频天线 | machine:ant_low、machine:ant_waveguide | 放置 antenna_mid ×1 | waveguide ×4 |
| machine:ant_high | 高频天线 | machine:ant_mid | 放置 antenna_high ×1 | waveguide ×4 |
| machine:ant_reflector | 反射面 | machine:ant_waveguide | 持有 reflector_panel ×8 | plate_aluminum ×4 |
| machine:ant_dish | 架一面大天线 | machine:ant_low、machine:ant_reflector | 放置 dish_low 或 dish_mid 或 dish_high ×1 | plate_steel ×8 |
