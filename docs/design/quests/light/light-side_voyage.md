# 远行与运输（light:side_voyage）

共 32 个任务。本文件由任务数据生成，不要手改。

| 任务 | 标题 | 前置 | 完成条件 | 奖励 |
| --- | --- | --- | --- | --- |
| light:v_rail | 铺一段铁轨 | light:iron | 放置 铁轨 ×32；持有 矿车 ×1 | 铁锭 ×8 |
| light:v_saddle | 鞍（可选） | light:iron | 持有 鞍 ×1 | 植物纤维 ×12 |
| light:vk_boat | 开船下水 | light:e_boat | 持有 vehicle_kit_boat ×1 | bread ×8 |
| light:v_booster | 加速轨 | light:v_rail | 放置 加速铁轨 ×4 | 铜锭 ×12 |
| light:v_plate | 钛板 | light:fac_titanium、light:press | 持有 plate_titanium ×64 | ingot_titanium ×8 |
| light:vb_titanium | 供货：钛（可选） | light:v_plate | 交付 plate_titanium ×32 | coke ×24；经验 10 |
| light:vk_car | 开车代步 | light:v_saddle | 持有 vehicle_kit_car ×1 | 煤块 ×24 |
| light:vp_wheels | 自己拼一辆车 | light:vk_car | 持有 vehicle_core ×1；持有 vehicle_wheel ×4；持有 vehicle_motor ×1 | iron_plate ×8 |
| light:v_longline | 长途线（可选） | light:v_booster | 放置 铁轨 或 加速铁轨 ×200 | 铁锭 ×24 |
| light:v_dock | 装卸站 | light:v_booster、light:hopper | 放置 dock_in ×1；放置 dock_out ×1 | 齿轮 ×8 |
| light:vk_truck | 卡车运货 | light:vk_car、light:v_dock | 持有 vehicle_kit_truck ×1 | 煤块 ×32 |
| light:vp_rotor | 旋翼飞行器 | light:vp_wheels、light:vk_plane | 放置 vehicle_rotor ×2；放置 vehicle_engine ×1 | 铁锭 ×16；经验 30 |
| light:v_dock_more | 液体和电也能运（可选） | light:v_dock | 放置 dock_fluid_in 或 dock_fluid_out 或 dock_power ×2 | iron_plate ×12 |
| light:v_pad | 发射坪 | light:v_plate、light:fac_casing_top | 放置 发射坪 ×9 | plate_titanium ×8 |
| light:vk_digger | 开挖掘车 | light:vk_car | 持有 vehicle_kit_digger ×1 | 铁锭 ×12 |
| light:vp_wing | 固定翼飞机 | light:vk_plane | 放置 vehicle_wing ×2；放置 vehicle_propeller ×1；放置 vehicle_engine ×1 | 铁锭 ×16；经验 30 |
| light:v_tanks | 燃料罐 | light:v_pad | 放置 燃料罐 ×8 | 煤块 ×32 |
| light:v_shell | 舱体与舱鼻 | light:v_pad、light:fac_board5 | 放置 舱体 ×1；放置 舱鼻 ×1 | casing_t5 ×1 |
| light:vk_plane | 开飞机 | light:vk_truck | 持有 vehicle_kit_plane ×1 | coke ×32 |
| light:vp_air | 气囊飞船 | light:vk_plane | 持有 vehicle_envelope ×4；持有 vehicle_burner ×1 | 白色布块 ×8 |
| light:v_fuel | 备燃料 | light:v_tanks、light:v_shell | 持有 coke 或 煤块 ×128 | bread ×16 |
| light:v_scout | 外域勘察 | light:v_fuel | 放置 远行舱控制台 ×1；持有 bread ×32；持有 木板 ×64 | 火把 ×64 |
| light:vb_ration | 供货：远征口粮（可选） | light:v_scout | 交付 bread 或 烤鱼 或 烤肉 ×32 | 煤块 ×32；经验 10 |
| light:vb_tungsten | 供货：钨（可选） | light:fac_tungsten | 交付 ingot_tungsten ×32 | coke ×32；经验 15 |
| light:v_drill | 远域钻机 | light:v_scout | 放置 voyage_drill ×1；放置 voyage_mast ×1；放置 voyage_strut ×4 | plate_titanium ×12 |
| light:v_tungsten_plate | 钨板（可选） | light:fac_tungsten、light:press | 持有 plate_tungsten ×16 | ingot_titanium ×8 |
| light:v_drill_field | 钻机场 | light:v_drill | 放置 voyage_drill ×4 | casing_t5 ×2 |
| light:v_launcher | 货运发射台 | light:v_drill | 放置 voyage_rail ×1；放置 voyage_pod ×1 | control_board_t5 ×1 |
| light:v_stock | 矿石入库 | light:v_launcher | 持有 钨矿 ×400 | chest_iron ×4；经验 30 |
| light:v_mixed | 钨钢储备 | light:v_stock、light:v_drill_field | 持有 ingot_tungsten ×128；持有 plate_titanium ×128 | casing_t5 ×4；经验 50 |
| light:s_cargo | 第一舱到家 | light:v_launcher | voyage:cargo_landed ×400 | coke ×32；经验 30 |
| light:s_cargo_line | 稳定货运线 | light:s_cargo、light:v_drill_field | voyage:cargo_landed ×3200 | casing_t5 ×2；经验 60 |
