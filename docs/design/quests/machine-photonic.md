# 光子芯片（machine:photonic）

共 9 个任务。本文件由任务数据生成，不要手改。

| 任务 | 标题 | 前置 | 完成条件 | 奖励 |
| --- | --- | --- | --- | --- |
| machine:photon_quartz | 备石英开线 |  | 交付 powder_quartz ×128 | slice_quartz ×16 |
| machine:photon_preform | 光纤预制棒 | machine:photon_quartz | 持有 fiber_preform ×4 | powder_quartz ×16 |
| machine:photon_blank | 波导晶片 | machine:photon_quartz | 持有 waveguide_blank ×16 | slice_quartz ×16 |
| machine:photon_fiber | 拉制光纤 | machine:photon_preform | 持有 optical_fiber ×64 | fiber_preform ×2 |
| machine:photon_etch | 刻写光路 | machine:photon_blank | 持有 waveguide_chip ×16 | waveguide_blank ×8 |
| machine:photon_laser | 激光源 | machine:photon_quartz | 交付 laser_source ×32 | ingot_silver ×8 |
| machine:photon_package | 光电共封装 | machine:photon_fiber、machine:photon_etch、machine:photon_laser | 持有 optical_module ×8 | laser_source ×4 |
| machine:photon_dispatch | 给调度装光路 | machine:photon_package | 合成 dispatch_controller ×1 | optical_fiber ×16；经验 80 |
| machine:photon_supply | 光模块供货（可选） | machine:photon_package | 交付 optical_module ×32 | control_board_t5 ×4；经验 120 |
