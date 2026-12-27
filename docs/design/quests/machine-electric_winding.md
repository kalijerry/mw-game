# 电气时代：绕组与绝缘（machine:electric_winding）

共 15 个任务。本文件由任务数据生成，不要手改。

| 任务 | 标题 | 前置 | 完成条件 | 奖励 |
| --- | --- | --- | --- | --- |
| machine:varnish | 熬绝缘漆 |  | 持有 insulating_varnish ×16 | resin ×8 |
| machine:enamel_tower | 立漆包塔 | machine:varnish | 放置 enamel_tower ×1 | wire ×16 |
| machine:heat_varnish | 耐热漆 | machine:varnish | 持有 heat_varnish ×4 | 石英 ×8 |
| machine:enameled_aluminum | 漆包铝线 | machine:enamel_tower | 机器产出 enameled_aluminum ×32 | wire_aluminum ×16 |
| machine:enameled_copper | 漆包铜线 | machine:enamel_tower | 机器产出 enameled_copper ×32 | wire ×16 |
| machine:silicone_varnish | 有机硅漆 | machine:heat_varnish | 持有 silicone_varnish ×4 | powder_silicon ×4 |
| machine:coil_copper | 绕铜线圈 | machine:enameled_copper | 持有 coil_copper ×8 | resin ×8 |
| machine:impregnator | 装浸漆罐 | machine:coil_copper | 放置 vacuum_impregnator ×1 | plate_steel ×4 |
| machine:impregnate | 浸漆烘干 | machine:impregnator | 机器产出 winding_untested_copper ×16 | insulating_varnish ×4 |
| machine:winding_heat | 耐热绕组 | machine:heat_varnish、machine:impregnator | 机器产出 winding_heat ×4 | coil_copper ×4 |
| machine:winding_silicone | 炉旁绕组 | machine:silicone_varnish、machine:impregnator | 机器产出 winding_silicone ×4 | coil_copper ×4 |
| machine:test_bench | 搭试车台 | machine:impregnate | 放置 motor_test_bench ×1 | iron_plate ×8 |
| machine:solvent | 回收溶剂 | machine:impregnate | 机器产出 insulating_varnish ×2，用waste_solvent | pipe ×8 |
| machine:winding_aluminum | 铝绕组 | machine:enameled_aluminum、machine:test_bench | 持有 winding_aluminum ×7 | wire_aluminum ×8 |
| machine:winding_copper | 匝间测试 | machine:test_bench | 机器产出 winding_copper ×14 | wire ×16 |
