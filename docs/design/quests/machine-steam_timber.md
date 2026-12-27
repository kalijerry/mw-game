# 木工厂（machine:steam_timber）

共 22 个任务。本文件由任务数据生成，不要手改。

| 任务 | 标题 | 前置 | 完成条件 | 奖励 |
| --- | --- | --- | --- | --- |
| machine:t_retort | 密闭干馏 | machine:v_boiler | 放置 wood_retort ×1 | firebrick ×8 |
| machine:t_charcoal | 第一窑炭 | machine:t_retort | 机器产出 wood_tar 2000 毫升 | pipe ×8 |
| machine:t_lathe | 旋切单板 | machine:t_retort | 放置 veneer_lathe ×1 | gear_brass ×2 |
| machine:t_gas | 木煤气别放掉 | machine:t_charcoal | 机器产出 wood_gas 4000 毫升 | iron_plate ×8 |
| machine:t_vinegar | 木醋的去处 | machine:t_charcoal | 放置 waste_disposer_t3 ×1 | iron_plate ×8 |
| machine:t_veneer | 成摞单板 | machine:t_lathe | 机器产出 veneer ×192 | 原木 ×16 |
| machine:t_hot | 回送煤气 | machine:t_gas | 机器产出 木炭 ×128 | 木炭 ×32 |
| machine:t_boiler | 木气锅炉 | machine:t_gas | 放置 gas_boiler ×1 | pipe ×8 |
| machine:t_press | 热压机 | machine:t_veneer | 放置 hot_press ×1 | iron_plate ×8 |
| machine:t_glue | 熬骨胶 | machine:t_press | 机器产出 glue ×32 | bone_meal ×16 |
| machine:t_kiln | 窑干房 | machine:t_gas | 放置 lumber_kiln ×1 | brick ×16 |
| machine:t_plywood | 胶合板 | machine:t_press | 机器产出 plywood ×64 | glue ×8 |
| machine:t_sawdust | 锯末不扔 | machine:t_press | 机器产出 fiberboard ×48 | sawdust ×32 |
| machine:t_dry | 第一垛干板 | machine:t_kiln | 机器产出 dry_lumber ×64 | 木板 ×32 |
| machine:t_yard | 不点火的晾法 | machine:t_kiln | 放置 drying_rack ×2 | 木板 ×32 |
| machine:t_boats | 胶合板船 | machine:t_plywood | 持有 木船 ×2 | plywood ×8 |
| machine:t_chests | 纤维板箱 | machine:t_sawdust | 持有 fiberboard ×16 | 储物箱 ×2 |
| machine:t_tank | 压力浸注罐 | machine:t_dry | 放置 pressure_impregnator ×1 | plate_brass ×8 |
| machine:t_treated | 防腐木 | machine:t_tank、machine:t_charcoal | 机器产出 treated_timber ×32 | dry_lumber ×16 |
| machine:t_track | 防腐枕木铺轨 | machine:t_treated | 持有 铁轨 ×64 | 铁锭 ×12 |
| machine:t_line | 锯烘浸一条线 | machine:t_treated、machine:t_hot | 放置 wood_retort ×2；放置 lumber_kiln ×1；放置 pressure_impregnator ×1 | pipe ×16 |
| machine:t_depot | 木料场 | machine:t_line | 交付 treated_timber ×128 | plate_brass ×16 |
