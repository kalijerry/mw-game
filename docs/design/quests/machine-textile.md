# 纺织与工业用布（machine:textile）

共 12 个任务。本文件由任务数据生成，不要手改。

| 任务 | 标题 | 前置 | 完成条件 | 奖励 |
| --- | --- | --- | --- | --- |
| machine:tx_vat | 沤麻的槽 |  | 放置 鞣皮缸 ×1 | 植物纤维 ×16 |
| machine:tx_ret | 第一批熟纤维 | machine:tx_vat | 机器产出 retted_fiber ×32 | 植物纤维 ×16 |
| machine:tx_spin | 纺细纱 | machine:tx_ret | 放置 spinner ×1；机器产出 fine_yarn ×16 | retted_fiber ×8 |
| machine:tx_filter | 给布上浆 | machine:tx_vat | 机器产出 filter_cloth ×8 | cloth ×4 |
| machine:tx_canvas | 密织帆布 | machine:tx_spin | 放置 loom ×1；持有 canvas ×8 | fine_yarn ×8 |
| machine:tx_separator | 滤布做隔膜 | machine:tx_filter | 机器产出 separator_film ×12 | filter_cloth ×4 |
| machine:tx_tape | 缠线的绝缘带 | machine:tx_spin | 机器产出 insulating_tape ×16 | fine_yarn ×8 |
| machine:tx_belt | 压传动带 | machine:tx_canvas | 持有 drive_belt ×8 | canvas ×4 |
| machine:tx_wing | 帆布蒙皮 | machine:tx_canvas | 合成 vehicle_wing ×24 | canvas ×4 |
| machine:tx_cable | 省铜板的电缆 | machine:tx_tape | 机器产出 cable ×32 | insulating_tape ×8 |
| machine:tx_conveyor | 带面传送带 | machine:tx_belt | 合成 传送带 ×24 | drive_belt ×4 |
| machine:tx_supply | 工业用布交货（可选） | machine:tx_canvas、machine:tx_filter | 交付 canvas ×32；交付 filter_cloth ×16 | 植物纤维 ×32 |
