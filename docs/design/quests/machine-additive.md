# 增材制造（machine:additive）

共 20 个任务。本文件由任务数据生成，不要手改。

| 任务 | 标题 | 前置 | 完成条件 | 奖励 |
| --- | --- | --- | --- | --- |
| machine:am_print_blade | 打叶片坯 |  | 放置 am_print_blade ×1 | am_fine_ni ×8 |
| machine:am_print_aged | 旧粉打叶片 | machine:am_print_blade | 放置 am_print_blade_aged ×1 | am_coarse_ni ×8 |
| machine:am_injector_print | 打喷注器 | machine:am_print_blade | 放置 am_print_injector ×1 | am_fine_ni ×8 |
| machine:am_exchanger_fine | 细粉换热芯 |  | 放置 am_print_exchanger ×1 | am_fine_al ×8 |
| machine:am_exchanger_fast | 粗粉换热芯 |  | 放置 am_print_exchanger_fast ×1 | am_coarse_al ×8 |
| machine:am_shell_fine | 细粉关节壳 |  | 放置 am_print_shell ×1 | am_fine_ti ×8 |
| machine:am_shell_fast | 粗粉关节壳 |  | 放置 am_print_shell_fast ×1 | am_coarse_ti ×8 |
| machine:am_spares | 现场补件 |  | 放置 am_print_gear ×1 | am_coarse_ti ×8 |
| machine:am_blisk_print | 整体叶轮打印机 | machine:am_scan_blade | 放置 am_print_blisk ×1 | am_fine_ni ×8 |
| machine:am_hip_blade | 热压叶片 | machine:am_print_blade | 放置 am_hip_blade ×1 | am_fine_ni ×8 |
| machine:am_injector | 喷注器出炉 | machine:am_injector_print | 持有 am_injector ×2 | am_fine_ni ×8 |
| machine:am_spare_stock | 补件入库 | machine:am_spares | 交付 gear_titanium ×16 | titanium_sponge ×8 |
| machine:am_blisk_hip | 压实整轮 | machine:am_blisk_print | 放置 am_hip_blisk ×1；放置 am_scan_blisk ×1 | am_fine_ni ×8 |
| machine:am_scan_blade | 扫描出叶片 | machine:am_hip_blade | 放置 am_scan_blade ×1 | superalloy_ingot ×4 |
| machine:am_engine | 一体喷注发动机 | machine:am_injector | 持有 rocket_engine_raw ×1 | copper_plate ×8 |
| machine:am_exchanger | 微通道换热 | machine:am_exchanger_fine | 持有 am_exchanger ×4 | plate_steel ×8 |
| machine:am_joint | 一体关节 | machine:am_shell_fine | 持有 joint_module ×4 | servo_motor ×4 |
| machine:am_blisk | 两只整体叶轮 | machine:am_blisk_hip | 持有 turbine_rotor_blisk ×2 | turbine_blade ×2 |
| machine:am_blades | 交付叶片 | machine:am_scan_blade | 交付 turbine_blade ×32 | plate_titanium ×16 |
| machine:am_heat_block | 打印热均衡块 | machine:am_exchanger | 持有 fission_heat_exchanger ×4 | plate_steel ×8 |
