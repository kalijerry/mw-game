# 车与船（machine:vehicle_land）

共 20 个任务。本文件由任务数据生成，不要手改。

| 任务 | 标题 | 前置 | 完成条件 | 奖励 |
| --- | --- | --- | --- | --- |
| machine:vehicle_land_core | 载具核心 |  | 合成 vehicle_core ×1 | 铁锭 ×8；木板 ×16 |
| machine:vehicle_land_wheel | 装轮子 | machine:vehicle_land_core | 放置 vehicle_wheel ×4 | 扩容背带 ×4；铁锭 ×4 |
| machine:vehicle_land_propeller | 推进桨 | machine:vehicle_land_core | 放置 vehicle_propeller ×1 | 木板 ×16；齿轮 ×2 |
| machine:vehicle_land_engine | 发动机 | machine:vehicle_land_wheel | 放置 vehicle_engine ×1 | 齿轮 ×4；plate_steel ×4 |
| machine:vehicle_land_fin | 舵 | machine:vehicle_land_propeller | 放置 vehicle_fin ×2 | 白色布块 ×4；木棒 ×8 |
| machine:vehicle_land_car | 小车下线 | machine:vehicle_land_engine | 持有 vehicle_kit_car ×1 | vehicle_wheel ×2；plate_steel ×8 |
| machine:vehicle_land_boat | 机动船下水 | machine:vehicle_land_propeller | 持有 vehicle_kit_boat ×1 | vehicle_propeller ×1；dock_in ×1 |
| machine:vehicle_land_motor | 电动机 | machine:vehicle_land_engine | 放置 vehicle_motor ×1 | cable_t1 ×8；battery_pack_t1 ×1 |
| machine:vehicle_land_docks | 装卸站台 | machine:vehicle_land_wheel | 放置 dock_out ×1；放置 dock_in ×1 | 漏斗 ×2；储物箱 ×2 |
| machine:vehicle_land_truck | 卡车下线 | machine:vehicle_land_car、machine:vehicle_land_docks | 持有 vehicle_kit_truck ×1 | dock_in ×1；dock_out ×1 |
| machine:vehicle_land_charge | 停车充电 | machine:vehicle_land_motor、machine:vehicle_land_docks | 放置 dock_power ×2 | cable_t1 ×16；battery_pack_t1 ×1 |
| machine:vehicle_land_fluid | 液体装卸 | machine:vehicle_land_docks | 放置 dock_fluid_out ×1；放置 dock_fluid_in ×1 | 玻璃 ×8；桶 ×2 |
| machine:vehicle_land_digger | 工程车下线 | machine:vehicle_land_truck | 持有 vehicle_kit_digger ×1 | 储物箱 ×4；plate_steel ×8 |
| machine:vehicle_land_haul_first | 第一车货 | machine:vehicle_land_docks | vehicle:hauled ×64 | 储物箱 ×2；铁锭 ×16 |
| machine:vehicle_land_road_first | 第一次上路 | machine:vehicle_land_wheel | vehicle:travel_land ×256 | vehicle_wheel ×2；plate_steel ×4 |
| machine:vehicle_land_sea_first | 离岸 | machine:vehicle_land_propeller | vehicle:travel_water ×256 | 木板 ×32；齿轮 ×4 |
| machine:vehicle_land_haul_bulk | 整批运输 | machine:vehicle_land_haul_first | vehicle:hauled ×1024 | 漏斗 ×4；plate_steel ×16 |
| machine:vehicle_land_road_long | 长途勘路 | machine:vehicle_land_road_first | vehicle:travel_land ×4096 | vehicle_engine ×2；rod_steel ×8 |
| machine:vehicle_land_sea_long | 远航 | machine:vehicle_land_sea_first | vehicle:travel_water ×4096 | vehicle_propeller ×2；铜锭 ×16 |
| machine:vehicle_land_contract | 运输合同 | machine:vehicle_land_haul_bulk | vehicle:hauled ×512 | 齿轮 ×16；铜锭 ×16 |
