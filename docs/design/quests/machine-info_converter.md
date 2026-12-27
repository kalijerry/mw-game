# 功率器件与直流输电（machine:info_converter）

共 28 个任务。本文件由任务数据生成，不要手改。

| 任务 | 标题 | 前置 | 完成条件 | 奖励 |
| --- | --- | --- | --- | --- |
| machine:cool_air | 风冷散热 | machine:rectifier_si | 合成 air_radiator ×2 | plate_aluminum ×4 |
| machine:sic_powder | 合成碳化硅 | machine:si_raw | 机器产出 sic_powder ×16 | graphite_powder ×8 |
| machine:cool_water | 水冷散热 | machine:cool_air | 持有 water_cooler ×1 | iron_plate ×6 |
| machine:si_module | 硅功率模块 | machine:si_raw | 机器产出 power_module_si ×16 | iron_plate ×8 |
| machine:cool_air_fit | 围着柜子放 | machine:cool_air | 放置 air_radiator ×2 | wire ×8 |
| machine:sic_boule | 升华长晶 | machine:sic_powder | 机器产出 sic_boule ×2 | powder_silicon ×8 |
| machine:cool_water_fit | 接上水管 | machine:cool_water | 放置 water_cooler ×1 | fluid_pipe ×8 |
| machine:power_scrap | 拆坏模块（可选） | machine:si_module | 交付 power_scrap ×8 | copper_plate ×8 |
| machine:sic_wafer | 切碳化硅片 | machine:sic_boule | 机器产出 sic_wafer ×16 | graphite_powder ×8 |
| machine:string_inv | 组串小逆变器 | machine:cool_water_fit | 持有 solar_inverter ×2 | control_board_t3 ×2 |
| machine:sic_kerf | 回收磨料（可选） | machine:sic_wafer | 交付 sic_kerf ×32 | sic_powder ×16 |
| machine:string_inv_fit | 一板一台 | machine:string_inv | 放置 solar_inverter ×2 | wire ×16 |
| machine:rectifier_si | 第一台整流柜 | machine:si_module | 放置 rectifier_si ×1 | wire ×16 |
| machine:sic_epi | 厚外延 | machine:sic_wafer | 机器产出 sic_epi_wafer ×16 | sic_wafer ×4 |
| machine:station_inv | 集中逆变站 | machine:string_inv | 持有 central_inverter ×1 | plate_aluminum ×8 |
| machine:station_inv_fit | 接到电网入口 | machine:station_inv | 放置 central_inverter ×1 | air_radiator ×1 |
| machine:filter | 装滤波组 | machine:rectifier_si | 放置 harmonic_filter ×1 | plate_aluminum ×8 |
| machine:sic_die | 离子注入 | machine:sic_epi | 机器产出 sic_die ×16 | ingot_silver ×2 |
| machine:sic_metal | 厚金属化 | machine:sic_die | 机器产出 sic_die_metal ×16 | copper_plate ×8 |
| machine:sic_press | 压接封装 | machine:sic_metal | 机器产出 sic_module_blank ×16 | ingot_silver ×2 |
| machine:sic_module | 老化筛选 | machine:sic_press | 机器产出 power_module_sic ×8 | copper_plate ×8 |
| machine:rectifier_sic | 碳化硅整流 | machine:sic_module、machine:filter | 放置 rectifier_sic ×1 | wire ×16 |
| machine:vfd | 给电机变频 | machine:sic_module、machine:filter | 放置 frequency_drive ×1 | wire ×16 |
| machine:inverter | 逆变柜 | machine:sic_module | 合成 inverter_cabinet ×1 | plate_aluminum ×8 |
| machine:station | 建换流站 | machine:inverter、machine:rectifier_sic | 放置 converter_station_t3 ×1 | wire ×16 |
| machine:dc_line | 拉直流线 | machine:station | 放置 dc_line ×128 | plate_aluminum ×16 |
| machine:station_t5 | 高压换流站（可选） | machine:dc_line | 放置 converter_station_t5 ×1 | ingot_silver ×4 |
| machine:module_supply | 模块供货（可选） | machine:station | 交付 power_module_sic ×64 | sic_powder ×32 |
