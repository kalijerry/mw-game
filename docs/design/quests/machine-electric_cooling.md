# 电气时代：冷却水与制冷（machine:electric_cooling）

共 25 个任务。本文件由任务数据生成，不要手改。

| 任务 | 标题 | 前置 | 完成条件 | 奖励 |
| --- | --- | --- | --- | --- |
| machine:cooling_tower | 凉水塔 |  | 放置 cooling_tower_wet_t4 ×1 | linkage ×4 |
| machine:air_cooler | 空冷器 | machine:cooling_tower | 放置 air_cooler_bank_t4 ×1 | gear_steel ×4 |
| machine:river_intake | 江水直流 | machine:cooling_tower | 放置 river_intake_t4 ×1 | plate_steel ×8 |
| machine:cooling_water_pipe | 冷却水回路 | machine:cooling_tower | 持有 cooling_water_pipe ×16 | iron_plate ×8 |
| machine:soft_water | 软化补水 | machine:cooling_tower | 机器产出 soft_water 4000 毫升 | lye ×4 |
| machine:cooling_water_main | 冷却水总管 | machine:cooling_water_pipe | 持有 cooling_water_main ×8 | linkage ×4 |
| machine:blowdown | 定量排污 | machine:soft_water | 机器产出 waste_water 2000 毫升 |  |
| machine:refrigerant | 充装冷媒 | machine:cooling_tower | 机器产出 refrigerant_cylinder ×2 | plate_steel ×4 |
| machine:quench_tank | 急冷槽 | machine:cooling_water_pipe | 放置 quench_tank_t4 ×1 | 铁锭 ×16 |
| machine:chiller_water | 冷水机组 | machine:refrigerant | 放置 chiller_water_t4 ×1 | plate_aluminum ×8 |
| machine:heat_recovery | 余热回收 | machine:chiller_water | 机器产出 warm_water 4000 毫升 |  |
| machine:quenched_iron | 急冷硬铁 | machine:quench_tank | 机器产出 hard_iron_ingot ×32 | 铁锭 ×16 |
| machine:cold_pipe | 冷管 | machine:chiller_water | 持有 cold_pipe ×8 | plate_steel ×4 |
| machine:cold_pipe_lagged | 保温冷管 | machine:cold_pipe | 持有 cold_pipe_lagged ×16 | plate_rubber ×8 |
| machine:chiller_brine | 盐水机组 | machine:refrigerant | 放置 chiller_brine_t4 ×1 | gear_steel ×8 |
| machine:quenched_gear | 硬铁齿轮 | machine:quenched_iron | 持有 齿轮 ×48 | 齿轮 ×8 |
| machine:quenched_stainless | 不锈钢急冷齿轮 | machine:quench_tank | 机器产出 gear_stainless ×8 |  |
| machine:jacket_reactor | 夹套反应釜 | machine:cold_pipe | 放置 jacket_reactor_t4 ×1 | control_board_t4 ×1 |
| machine:cold_exchanger | 深度冷却器 | machine:cold_pipe | 放置 cold_exchanger_t4 ×1 | gear_steel ×4 |
| machine:cold_mains | 冷总管布网 | machine:chiller_brine | 持有 cold_main_lagged ×8 | plate_steel ×8 |
| machine:brine_freezer | 盐水冷冻机 | machine:chiller_brine | 放置 brine_freezer_t4 ×1 | control_board_t4 ×1 |
| machine:jacket_polyethylene | 控温聚乙烯 | machine:jacket_reactor | 机器产出 polyethylene_melt 10000 毫升 | plate_steel ×8 |
| machine:chilled_air_supply | 冷空气供应 | machine:cold_exchanger | 机器产出 chilled_air 32000 毫升 |  |
| machine:frozen_brine | 冷冻析盐 | machine:brine_freezer | 机器产出 salt ×32 | salt ×8 |
| machine:cryo_rubber | 低温碎胶 | machine:brine_freezer | 机器产出 powder_rubber ×16 | plate_rubber ×4 |
