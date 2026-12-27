# 裂变与核燃料（machine:info_fission）

共 17 个任务。本文件由任务数据生成，不要手改。

| 任务 | 标题 | 前置 | 完成条件 | 奖励 |
| --- | --- | --- | --- | --- |
| machine:u_ore | 铀粉 |  | 持有 powder_uranium ×16 | coke ×16 |
| machine:u_ingot | 铀锭 | machine:u_ore | 持有 ingot_uranium ×8 | powder_uranium ×6 |
| machine:u_rod | 铀杆 | machine:u_ingot | 交付 rod_uranium ×8 | ingot_uranium ×4 |
| machine:u_leach | 硝酸浸出 | machine:u_ore | 机器产出 uranyl_solution 1600 毫升 | 玻璃 ×16 |
| machine:fuel_core | 堆芯燃料棒 | machine:u_pellet | 持有 fission_fuel_rod ×8 | plate_titanium ×8 |
| machine:fuel_pool | 新燃料棒（可选） | machine:u_rod | 持有 fission_rod_fresh ×8 | iron_plate ×8 |
| machine:u_cake | 沉出黄饼 | machine:u_leach | 持有 yellowcake ×16 | coke ×8 |
| machine:core_shell | 堆壳 | machine:fuel_core | 放置 fission_core_casing_t3 ×24 | plate_titanium ×16 |
| machine:spent | 乏燃料储运桶（可选） | machine:fuel_pool | 放置 spent_rod_cask ×1 | plate_titanium ×8 |
| machine:u_enrich | 离心富集 | machine:u_cake | 机器产出 enriched_uranium_hexafluoride 400 毫升 | plate_titanium ×8 |
| machine:core_buffer | 散热的另一手（可选） | machine:core_shell | 放置 fission_coolant_cell 或 fission_plating ×1 | rod_uranium ×8 |
| machine:steam_port | 蒸汽回路 | machine:core_shell | 放置 fission_steam_port_t3 ×1 | pipe ×16 |
| machine:reactor_hall | 反应堆厂房（可选） | machine:core_shell | 放置 plant_terminal_reactor ×1 | plate_titanium ×8 |
| machine:u_pellet | 烧结芯块 | machine:u_enrich | 持有 uranium_pellet ×16 | rod_uranium ×4 |
| machine:u_dissolve | 溶开乏燃料 | machine:spent | 机器产出 spent_fuel_liquor 1600 毫升 | 玻璃 ×8 |
| machine:u_partition | 分出铀来 | machine:u_dissolve | 持有 high_level_waste ×8 | powder_uranium ×16 |
| machine:u_vitrify | 把残渣封进玻璃 | machine:u_partition | 持有 vitrified_waste ×4 | 玻璃 ×16 |
