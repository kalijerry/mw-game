# 锅炉与燃机（machine:power_heat）

共 12 个任务。本文件由任务数据生成，不要手改。

| 任务 | 标题 | 前置 | 完成条件 | 奖励 |
| --- | --- | --- | --- | --- |
<<<<<<< HEAD
| machine:small_boiler | 小锅炉 |  | 放置 boiler_small_t0 ×1 | 经验 10 |
| machine:incinerator | 焚烧发电 |  | 放置 incinerator_t1 ×1 | 经验 10 |
| machine:large_incinerator | 大型焚烧炉 | machine:incinerator | 放置 incinerator_large_controller_t3 ×1 | 经验 30 |
| machine:steam_engine | 蒸汽机 | machine:small_boiler | 放置 steam_engine_t0 或 steam_engine_t1 或 steam_engine_t2 ×1 | 经验 15 |
| machine:fuel_generator | 燃料发电机 |  | 放置 generator_t2 ×1 | 经验 15 |
| machine:solar_boiler | 日照锅炉 | machine:steam_engine、machine:steam_buffer | 放置 solar_boiler_t0 ×1 | 经验 20 |
| machine:steam_buffer | 缓汽罐 | machine:small_boiler | 放置 steam_tank_t0 ×1 | 经验 10 |
=======
| machine:small_boiler | 小锅炉 |  | 放置 boiler_small_t0 ×1 | 煤块 ×16 |
| machine:incinerator | 焚烧发电 |  | 放置 incinerator_t1 ×1 | 铁锭 ×6 |
| machine:large_incinerator | 大型焚烧炉 | machine:incinerator | 放置 incinerator_large_controller_t3 ×1 | 经验 30 |
| machine:steam_engine | 蒸汽机 | machine:small_boiler | 放置 steam_engine_t0 或 steam_engine_t1 或 steam_engine_t2 ×1 | iron_plate ×6 |
| machine:fuel_generator | 燃料发电机 |  | 放置 generator_t2 ×1 | 煤块 ×32 |
| machine:solar_boiler | 日照锅炉 | machine:steam_engine、machine:steam_buffer | 放置 solar_boiler_t0 ×1 | 经验 20 |
| machine:steam_buffer | 缓汽罐 | machine:small_boiler | 放置 steam_tank_t0 ×1 | 铁锭 ×6 |
>>>>>>> origin/main
| machine:combustion_chamber | 燃烧室 | machine:fuel_generator | 放置 combustion_chamber_controller_t3 ×1 | 经验 30 |
| machine:gas_generator | 燃气发电机 | machine:fuel_generator | 放置 gas_generator_t1 或 gas_generator_t2 ×1 | 经验 20 |
| machine:liquid_boiler | 燃油锅炉 | machine:steam_engine | 放置 boiler_firebox_liquid_t2 ×1 | iron_plate ×12 |
| machine:relief | 泄压阀（可选） | machine:steam_buffer | 放置 steam_relief_valve_t0 ×1 | 经验 10 |
<<<<<<< HEAD
| machine:turbine | 大型汽轮机 | machine:liquid_boiler | 放置 turbine_controller_t3 ×1；持有 turbine_rotor_iron 或 turbine_rotor_steel 或 turbine_rotor_titanium 或 turbine_rotor_refractory ×1 | 经验 40 |
=======
| machine:turbine | 大型汽轮机 | machine:liquid_boiler | 放置 turbine_controller_t3 ×1；持有 turbine_rotor_iron 或 turbine_rotor_steel 或 turbine_rotor_titanium 或 turbine_rotor_refractory ×1 | ingot_steel ×8 |
>>>>>>> origin/main
