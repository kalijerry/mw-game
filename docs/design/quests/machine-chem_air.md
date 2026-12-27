# 空分与低温（machine:chem_air）

共 19 个任务。本文件由任务数据生成，不要手改。

| 任务 | 标题 | 前置 | 完成条件 | 奖励 |
| --- | --- | --- | --- | --- |
| machine:ar_plant | 大空分机 |  | 放置 air_separator_t3 ×1 | iron_plate ×16 |
| machine:ar_compress | 压缩空气 | machine:ar_plant | 机器产出 compressed_air 8000 毫升 | copper_plate ×8 |
| machine:ar_precool | 预冷 | machine:ar_compress | 机器产出 chilled_air 8000 毫升 | fluid_pipe_t2 ×8 |
| machine:ar_liquid_n | 液氮 | machine:ar_precool | 机器产出 liquid_nitrogen 4000 毫升 | 玻璃 ×8 |
| machine:ar_argon | 氩气 | machine:ar_precool | 机器产出 argon 800 毫升 | iron_plate ×8 |
| machine:ar_grind | 深冷磨胶 | machine:ar_liquid_n | 机器产出 powder_rubber ×16 | plate_rubber ×8 |
| machine:ar_recover | 冷量回收 | machine:ar_liquid_n | 确认 | fluid_pipe_t3 ×4 |
| machine:ar_lox | 液氧 | machine:ar_liquid_n | 机器产出 liquid_oxygen 4000 毫升 | tank_t1 ×1 |
| machine:ar_neon | 氖和氦 | machine:ar_liquid_n | 机器产出 neon 200 毫升 | copper_plate ×8 |
| machine:ar_lox_cumene | 液氧氧化 | machine:ar_lox | 确认 | wire ×16 |
| machine:ar_heavy | 氪和氙 | machine:ar_argon | 机器产出 krypton 200 毫升 | 玻璃 ×8 |
| machine:ar_helium | 攒氦气 | machine:ar_neon | 机器产出 helium 200 毫升 | iron_plate ×8 |
| machine:ar_krypton_cell | 氪离子燃料罐 | machine:ar_heavy | 持有 ion_cell_krypton ×2 | coke ×32 |
| machine:ar_xenon | 攒氙气 | machine:ar_heavy | 机器产出 xenon 100 毫升 | wire ×16 |
| machine:ar_leak | 氦检漏 | machine:ar_helium | 机器产出 pipe_sealed_t3 ×8 | pipe_t3 ×8 |
| machine:ar_neon_lamp | 氖灯标线 | machine:ar_neon | 放置 deco_star_lamp ×8 | wire ×8 |
| machine:ar_krypton_lamp | 充氪顶灯 | machine:ar_heavy | 放置 ceiling_lamp ×8 | iron_plate ×8 |
| machine:ar_xenon_lamp | 氙气大灯 | machine:ar_xenon | 放置 deco_lamp ×4 | resonance_crystal ×1 |
| machine:ar_xenon_cell | 氙离子燃料罐 | machine:ar_xenon | 持有 ion_cell_xenon ×4 | coke ×32 |
