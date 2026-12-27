# 空中航行（machine:vehicle_air）

共 11 个任务。本文件由任务数据生成，不要手改。

| 任务 | 标题 | 前置 | 完成条件 | 奖励 |
| --- | --- | --- | --- | --- |
| machine:vehicle_air_envelope | 气囊布 |  | 合成 vehicle_envelope ×64 | 白色布块 ×16；植物纤维 ×16 |
| machine:vehicle_air_burner | 气囊加热器 | machine:vehicle_air_envelope | 放置 vehicle_burner ×1 | 篝火 ×1；铜锭 ×8 |
| machine:vehicle_air_gyro | 陀螺仪 | machine:vehicle_air_envelope | 放置 vehicle_gyro ×1 | gear_aluminum ×4；circuit ×2 |
| machine:vehicle_air_balloon | 飞艇气囊 | machine:vehicle_air_burner | 放置 vehicle_envelope ×128 | vehicle_envelope ×32；vehicle_burner ×1 |
| machine:vehicle_air_rotor | 升力桨 | machine:vehicle_air_gyro | 放置 vehicle_rotor ×4 | plate_aluminum ×8；rod_aluminum ×8 |
| machine:vehicle_air_wing | 机翼 | machine:vehicle_air_gyro | 放置 vehicle_wing ×12 | plate_aluminum ×8；vehicle_propeller ×1 |
| machine:vehicle_air_first_flight | 升空航行 | machine:vehicle_air_balloon | vehicle:travel_air ×256 | vehicle_envelope ×32；篝火 ×2 |
| machine:vehicle_air_airship | 飞艇出库 | machine:vehicle_air_balloon | 持有 vehicle_kit_airship ×1 | vehicle_burner ×2；vehicle_envelope ×64 |
| machine:vehicle_air_plane | 飞机下线 | machine:vehicle_air_wing | 持有 vehicle_kit_plane ×1 | vehicle_wing ×12；vehicle_fin ×4 |
| machine:vehicle_air_long_flight | 长途航线 | machine:vehicle_air_first_flight | vehicle:travel_air ×4096 | vehicle_rotor ×2；plate_aluminum ×16 |
| machine:vehicle_air_route | 定期航班 | machine:vehicle_air_long_flight | vehicle:travel_air ×2048 | vehicle_fin ×6；circuit ×4 |
