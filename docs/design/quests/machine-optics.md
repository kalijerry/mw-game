# 光学件（machine:optics）

共 17 个任务。本文件由任务数据生成，不要手改。

| 任务 | 标题 | 前置 | 完成条件 | 奖励 |
| --- | --- | --- | --- | --- |
| machine:optic_batch | 配一炉料 |  | 持有 optical_batch ×16 | powder_quartz ×8 |
| machine:optic_lehr | 慢慢退火 | machine:optic_batch | 放置 annealing_lehr ×1 | optical_batch ×8 |
| machine:optic_blank | 第一批毛坯 | machine:optic_lehr | 持有 optical_blank ×32 | optical_batch ×8 |
| machine:optic_grinder | 铣出镜坯 | machine:optic_blank | 放置 lens_grinder ×1 | 水桶 ×1 |
| machine:optic_powder | 抛光粉 | machine:optic_blank | 持有 polishing_powder ×8 | iron_dust ×8 |
| machine:optic_polisher | 抛光上机 | machine:optic_grinder、machine:optic_powder | 放置 lens_polisher ×1 | polishing_powder ×8 |
| machine:optic_flat | 抛光镜片 | machine:optic_polisher | 持有 polished_flat ×32 | polishing_powder ×8 |
| machine:optic_slurry | 粉浆回收 | machine:optic_flat | 交付 polish_slurry ×32 | polishing_powder ×4 |
| machine:optic_coater | 开镀膜机 | machine:optic_flat | 放置 coating_chamber ×1 | powder_quartz ×8 |
| machine:optic_hr | 高反镜片 | machine:optic_coater | 持有 film_hr_gas 或 film_hr_crystal 或 film_hr_diode ×8 | powder_titanium ×4 |
| machine:optic_split | 分光镜片 | machine:optic_coater | 持有 film_split_gas 或 film_split_crystal 或 film_split_diode ×8 | powder_quartz ×4 |
| machine:optic_ar | 增透镜片 | machine:optic_coater | 持有 lens_ar ×8 | powder_quartz ×4 |
| machine:optic_tube | 封一支放电管 | machine:optic_coater | 持有 gas_tube ×1 | wire ×4 |
| machine:optic_crystal | 长一块钛宝石 | machine:optic_coater | 持有 ti_sapphire ×1 | powder_titanium ×1 |
| machine:optic_chip | 二极管芯片 | machine:optic_coater | 持有 diode_chip ×4 | slice_silicon ×2 |
| machine:optic_cavity | 搭谐振腔 | machine:optic_hr、machine:optic_split | 持有 resonator_gas 或 resonator_crystal 或 resonator_diode ×1 | plate_titanium ×4 |
| machine:laser_first | 点亮第一台激光 | machine:optic_cavity | 放置 gas_laser 或 crystal_laser 或 diode_laser ×1 | plate_steel ×4 |
