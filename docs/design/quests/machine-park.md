# 园区管廊（machine:park）

共 23 个任务。本文件由任务数据生成，不要手改。

| 任务 | 标题 | 前置 | 完成条件 | 奖励 |
| --- | --- | --- | --- | --- |
| machine:pk_inlet | 管廊进口站 | machine:co_converter | 放置 park_inlet ×1 | plate_steel ×16 |
| machine:pk_outlet | 管廊出口站 | machine:pk_inlet | 放置 park_outlet ×1 | pipe ×16 |
| machine:pk_pipe | 铺第一段管廊 | machine:pk_outlet | 放置 park_pipe ×1 | plate_steel ×16 |
| machine:pk_air | 集中空压站 | machine:pk_main | 放置 air_compressor_station ×1 | plate_steel ×24 |
| machine:pk_gas | 副产气进管廊 | machine:pk_pipe | park:gas ×1 | coke ×32 |
| machine:pk_lag | 给蒸汽管保温 | machine:pk_pipe | 放置 park_pipe_lagged ×1 | brick ×32 |
| machine:pk_airnet | 压缩空气总管 | machine:pk_air | park:air ×1 | gear_steel ×16 |
| machine:pk_holder | 气柜稳压 | machine:pk_gas | 放置 gas_holder ×1 | plate_steel ×32 |
| machine:pk_steam | 第一口园区蒸汽 | machine:pk_lag | park:steam ×1 | gear_steel ×8 |
| machine:pk_turbine | 背压汽轮机 | machine:pk_steam | 放置 back_pressure_turbine ×1 | plate_brass ×16 |
| machine:pk_exchanger | 换热站 | machine:pk_turbine | 放置 heat_station ×1 | iron_plate ×16 |
| machine:pk_half | 半柜气 | machine:pk_holder | park:holder_half ×1 | tube_steel ×16 |
| machine:pk_main | 干管 | machine:pk_steam | 放置 park_main ×1 | pipe ×16 |
| machine:pk_priority | 谁先用 | machine:pk_steam | park:priority ×1 | rod_steel ×16 |
| machine:pk_hp | 高压干线 | machine:pk_turbine | park:high_steam ×1 | gear_brass ×8 |
| machine:pk_hotwater | 热水出站 | machine:pk_exchanger | 机器产出 hot_water 20000 毫升 | salt ×32 |
| machine:pk_vent | 放空去火炬 | machine:pk_half | park:vented ×1 | firebrick ×16 |
| machine:pk_main_lag | 保温干管 | machine:pk_main | 放置 park_main_lagged ×1 | brick ×32 |
| machine:pk_hotnet | 热水管网 | machine:pk_hotwater | park:hot_water ×1 | pipe ×16 |
| machine:pk_coal64 | 省下第一车煤 | machine:pk_steam | park:coal_64 ×1 | 煤块 ×32 |
| machine:pk_digester | 加温沼气池 | machine:pk_hotnet | 放置 heated_digester ×1 | control_board_t4 ×1 |
| machine:pk_cure | 热水养护 | machine:pk_hotnet | 放置 steam_dryer ×1 | cement ×16 |
| machine:pk_coal512 | 全园联供 | machine:pk_coal64、machine:pk_priority | park:coal_512 ×1 | plate_brass ×32 |
