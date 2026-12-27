# 轨道站（machine:smart_orbit）

共 36 个任务。本文件由任务数据生成，不要手改。

| 任务 | 标题 | 前置 | 完成条件 | 奖励 |
| --- | --- | --- | --- | --- |
| machine:orb_ring | 捕获环 |  | 机器产出 orb_ring ×1 | plate_titanium ×2 |
| machine:orb_bus | 柔性汇流带 |  | 机器产出 orb_bus ×1 | wire_tungsten ×2 |
| machine:orb_stack | 制氧电解堆 |  | 机器产出 orb_stack ×1 | plate_aluminum ×2 |
| machine:orb_isolator | 隔振座 |  | 机器产出 orb_isolator ×1 | plate_titanium ×2 |
| machine:orb_hub | 对接核心舱 | machine:orb_ring | 机器产出 orb_hub ×1 | wire_tungsten ×2 |
| machine:orb_grid | 配电舱 | machine:orb_bus | 机器产出 orb_grid ×1 | plate_aluminum ×2 |
| machine:orb_air | 供氧舱 | machine:orb_stack | 机器产出 orb_air ×1 | plate_titanium ×2 |
| machine:orb_lab | 微重力实验舱 | machine:orb_isolator | 机器产出 orb_lab ×1 | wire_tungsten ×2 |
| machine:orb_hub_ship | 核心舱入箭 | machine:orb_hub | 持有 orb_hub_ship ×1 | propellant_can ×2 |
| machine:orb_grid_ship | 配电舱入箭 | machine:orb_grid | 持有 orb_grid_ship ×1 | propellant_can ×2 |
| machine:orb_air_ship | 供氧舱入箭 | machine:orb_air | 持有 orb_air_ship ×1 | propellant_can ×2 |
| machine:orb_lab_ship | 实验舱入箭 | machine:orb_lab | 持有 orb_lab_ship ×1 | propellant_can ×2 |
| machine:orb_datum | 对接基准 | machine:orb_hub_ship | 持有 orb_datum ×1 | 经验 600 |
| machine:orb_voltage | 电压基准 | machine:orb_grid_ship | 持有 orb_voltage ×1 | 经验 600 |
| machine:orb_pressure | 压力基准 | machine:orb_air_ship | 持有 orb_pressure ×1 | 经验 600 |
| machine:orb_blank | 四舱对接 | machine:orb_lab_ship | 持有 orb_blank ×1 | 经验 600 |
| machine:orb_rack | 快换电池架 | machine:orb_grid | 机器产出 orb_rack ×1 | wire_tungsten ×2 |
| machine:orb_flask | 隔热水箱 | machine:orb_air | 机器产出 orb_flask ×1 | wire_tungsten ×2 |
| machine:orb_battery | 在轨电池组 | machine:orb_rack | 机器产出 orb_battery ×1 | plate_aluminum ×2 |
| machine:orb_ice | 制氧冰包 | machine:orb_flask | 机器产出 orb_ice ×1 | plate_aluminum ×2 |
| machine:orb_power_ship | 换电补给 | machine:orb_battery | 持有 orb_power_ship ×1 | propellant_can ×2 |
| machine:orb_ice_ship | 供氧补给 | machine:orb_ice | 持有 orb_ice_ship ×1 | propellant_can ×2 |
| machine:orb_seed | 定向晶种 | machine:orb_lab | 机器产出 orb_seed ×1 | wire_tungsten ×2 |
| machine:orb_preform | 光纤预制棒 | machine:orb_lab | 机器产出 orb_preform ×1 | plate_aluminum ×2 |
| machine:orb_charge | 弥散粉料 | machine:orb_lab | 机器产出 orb_charge ×1 | plate_titanium ×2 |
| machine:orb_gauge | 四点标定 | machine:orb_datum、machine:orb_voltage、machine:orb_pressure、machine:orb_blank | 机器产出 orb_gauge ×1 | wire_tungsten ×2 |
| machine:orb_crucible | 悬浮生长盒 | machine:orb_seed | 机器产出 orb_crucible ×1 | plate_aluminum ×2 |
| machine:orb_spool | 恒张力卷筒 | machine:orb_preform | 机器产出 orb_spool ×1 | plate_titanium ×2 |
| machine:orb_ampoule | 无壁熔滴包 | machine:orb_charge | 机器产出 orb_ampoule ×1 | wire_tungsten ×2 |
| machine:orb_crystal_ship | 在轨长晶 | machine:orb_crucible | 持有 orb_crystal_ship ×1 | propellant_can ×2 |
| machine:orb_fiber_ship | 在轨拉丝 | machine:orb_spool | 持有 orb_fiber_ship ×1 | propellant_can ×2 |
| machine:orb_alloy_ship | 在轨熔滴 | machine:orb_ampoule | 持有 orb_alloy_ship ×1 | propellant_can ×2 |
| machine:orb_crystal | 无重力晶片 | machine:orb_crystal_ship、machine:orb_power_ship、machine:orb_ice_ship | 持有 orb_crystal ×4 | 经验 600 |
| machine:orb_fiber | 低损光纤 | machine:orb_fiber_ship、machine:orb_power_ship、machine:orb_ice_ship | 持有 orb_fiber ×8 | 经验 600 |
| machine:orb_alloy | 均质合金 | machine:orb_alloy_ship、machine:orb_power_ship、machine:orb_ice_ship | 持有 orb_alloy ×2 | 经验 600 |
| machine:orb_reference | 跃迁相位基准器 | machine:orb_gauge、machine:orb_crystal、machine:orb_fiber、machine:orb_alloy | 持有 orb_reference ×1 | 经验 600 |
