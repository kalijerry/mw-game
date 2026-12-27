# 稀土与强磁（machine:ore_rare）

共 20 个任务。本文件由任务数据生成，不要手改。

| 任务 | 标题 | 前置 | 完成条件 | 奖励 |
| --- | --- | --- | --- | --- |
| machine:rare_digest | 硫酸分解重砂 |  | 机器产出 rare_earth_concentrate ×8 | 铁锭 ×32 |
| machine:rare_solvent | 备好萃取溶剂 |  | 机器产出 solvent 16000 毫升 | 煤块 ×32 |
| machine:rare_groups | 分出轻重两组 | machine:rare_digest、machine:rare_solvent | 机器产出 light_earth_mix ×8 | 铁锭 ×32 |
| machine:rare_fraction | 轻稀土细分 | machine:rare_groups | 机器产出 oxide_samarium ×4 | 铁锭 ×32 |
| machine:rare_light | 钕和铈 | machine:rare_groups | 机器产出 oxide_neodymium ×8 | 铁锭 ×32 |
| machine:rare_heavy | 镝和钇 | machine:rare_groups | 机器产出 oxide_dysprosium ×4 | 煤块 ×32 |
| machine:rare_samarium | 钐铁磁钢 | machine:rare_fraction | 机器产出 magnet_samarium ×8 | iron_dust ×32 |
| machine:rare_cerium | 铈的去处 | machine:rare_light | 交付 oxide_cerium ×16 | catalyst ×4 |
| machine:rare_blank | 烧结磁钢毛坯 | machine:rare_light、machine:rare_heavy | 机器产出 magnet_blank ×8 | wire ×32 |
| machine:rare_yttrium | 钇砖 | machine:rare_heavy | 交付 oxide_yttrium ×8 | refractory_brick ×8 |
| machine:rare_bearing | 磁悬浮轴承 | machine:rare_samarium | 机器产出 magnetic_bearing ×4 | iron_rod ×16 |
| machine:rare_orient | 取向压型 | machine:rare_fraction、machine:rare_blank | 机器产出 oriented_compact ×12 | wire ×32 |
| machine:rare_strip | 速凝薄片 | machine:rare_orient | 机器产出 magnet_flake ×16 | 铁锭 ×32 |
| machine:rare_magnet | 装成稀土磁钢 | machine:rare_blank | 机器产出 magnet_rare_earth ×8 | iron_rod ×8 |
| machine:rare_magnetize | 批量充磁 | machine:rare_orient、machine:rare_magnet | 机器产出 magnet_rare_earth ×64 | casing_t3 ×2 |
| machine:rare_decrepitate | 吸氢破碎 | machine:rare_strip | 机器产出 magnet_powder ×16 | wire ×32 |
| machine:rare_motor | 稀土永磁电机 | machine:rare_magnet | 机器产出 motor_rare_earth ×4 | casing_t3 ×2 |
| machine:rare_supply | 磁钢长期供货（可选） | machine:rare_magnet | 交付 magnet_rare_earth ×16 | 经验 60 |
| machine:rare_generator | 高效发电机 | machine:rare_motor | 放置 generator_rare_earth_t3 ×1 | 煤块 ×64 |
| machine:rare_crane | 电机上堆垛机 | machine:rare_motor | 放置 stacker_crane_t4 ×1 | 铁锭 ×32 |
