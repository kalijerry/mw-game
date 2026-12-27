# 电气时代：过滤与看管（machine:electric_control）

共 14 个任务。本文件由任务数据生成，不要手改。

| 任务 | 标题 | 前置 | 完成条件 | 奖励 |
| --- | --- | --- | --- | --- |
| machine:console | 一处看全厂 |  | 放置 control_console ×1 | plate_aluminum ×4 |
| machine:inline_filter | 直插过滤 |  | 放置 inline_filter ×1 | copper_plate ×8 |
| machine:cover_readout | 管上读数 |  | 持有 cover_readout ×1 | 玻璃 ×4 |
| machine:console_alarm | 停工要出声 | machine:console | 放置 alarm_siren ×1 | 经验 30 |
| machine:inline_regulator | 定量放行 | machine:inline_filter | 放置 inline_regulator ×1 | copper_plate ×8 |
| machine:inline_splitter | 按份分料 | machine:inline_filter | 放置 inline_splitter ×1 | plate_aluminum ×4 |
| machine:cover_signal | 管上出信号 | machine:cover_readout | 持有 cover_signal ×1 | 信号线 ×8 |
| machine:inline_recipe | 按配方放行 | machine:inline_regulator | 放置 inline_recipe_filter ×1 | copper_plate ×8 |
| machine:cover_switch | 到数就停 | machine:cover_signal | 持有 cover_switch ×1 | 信号线 ×8 |
| machine:control_hold | 产线联锁 | machine:console_alarm、machine:cover_switch | 交付 plate_aluminum ×96 | plate_rubber ×8 |
| machine:stock_sensor | 不装面件也能读库存 | machine:cover_signal | 放置 sensor_stock ×1 | 信号线 ×16 |
| machine:threshold_refill | 补到九成就停 | machine:stock_sensor、machine:cover_switch | 放置 threshold_switch ×1 | 信号线 ×16 |
| machine:process_regulator | 整定一台机器 | machine:stock_sensor | 放置 process_regulator ×1 | 信号线 ×16 |
| machine:control_room | 一键开停车 | machine:process_regulator | 放置 control_room_panel ×1 | 信号线 ×16 |
