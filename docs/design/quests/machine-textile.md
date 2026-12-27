# 纺织与工业用布（machine:textile）

共 17 个任务。本文件由任务数据生成，不要手改。

| 任务 | 标题 | 前置 | 完成条件 | 奖励 |
| --- | --- | --- | --- | --- |
| machine:tx_vat | 沤麻的槽 |  | 放置 鞣皮缸 ×1 | 植物纤维 ×16 |
| machine:tx_ret | 第一批熟纤维 | machine:tx_vat | 机器产出 沤制纤维 ×32 | 植物纤维 ×16 |
| machine:tx_spin | 纺细纱 | machine:tx_ret | 放置 spinner ×1；机器产出 细纱 ×16 | 沤制纤维 ×8 |
| machine:tx_filter | 给布上浆 | machine:tx_vat | 机器产出 滤布 ×8 | cloth ×4 |
| machine:tx_bleach | 草木灰漂布 | machine:tx_filter | 机器产出 漂白布 ×16 | cloth ×4 |
| machine:tx_card | 梳一梳再纺 | machine:tx_spin | 机器产出 梳理条 ×32 | 沤制纤维 ×8 |
| machine:tx_canvas | 密织帆布 | machine:tx_spin | 放置 loom ×1；持有 帆布 ×8 | 细纱 ×8 |
| machine:tx_separator | 滤布做隔膜 | machine:tx_filter | 机器产出 separator_film ×12 | 滤布 ×4 |
| machine:tx_tape | 缠线的绝缘带 | machine:tx_spin | 机器产出 绝缘带 ×16 | 细纱 ×8 |
| machine:tx_glider | 轻翼 | machine:tx_bleach | 合成 glider ×1 | 漂白布 ×4 |
| machine:tx_ply | 两股并一股 | machine:tx_card、machine:tx_canvas | 机器产出 并捻线 ×32 | 细纱 ×8 |
| machine:tx_belt | 压传动带 | machine:tx_canvas | 持有 传动带 ×8 | 帆布 ×4 |
| machine:tx_wing | 帆布蒙皮 | machine:tx_canvas | 合成 vehicle_wing ×24 | 帆布 ×4 |
| machine:tx_cable | 省铜板的电缆 | machine:tx_tape | 机器产出 cable ×32 | 绝缘带 ×8 |
| machine:tx_dye | 浸染色布 | machine:tx_bleach | 机器产出 蓝色布块 ×16 | 漂白布 ×4 |
| machine:tx_conveyor | 带面传送带 | machine:tx_belt | 合成 传送带 ×24 | 传动带 ×4 |
| machine:tx_supply | 工业用布交货（可选） | machine:tx_canvas、machine:tx_filter | 交付 帆布 ×32；交付 滤布 ×16 | 植物纤维 ×32 |
