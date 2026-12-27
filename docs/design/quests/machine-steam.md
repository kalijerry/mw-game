# 蒸汽时代（machine:steam）

共 36 个任务。本文件由任务数据生成，不要手改。

| 任务 | 标题 | 前置 | 完成条件 | 奖励 |
| --- | --- | --- | --- | --- |
| machine:m_crusher | 粉碎机 | base:iron | 持有 crusher ×1 |  |
| machine:m_press | 冲压机 | base:iron | 持有 press ×1 |  |
| machine:m_lathe | 车床 | base:iron | 合成 lathe_t1 ×1 |  |
| machine:m_former | 成形机 | base:iron | 合成 former_t1 ×1 |  |
| machine:a_alloyer | 合金炉 | machine:m_assembler | 持有 alloyer_t1 ×1 |  |
| machine:a_zinc | 挖锌 | base:iron | 持有 锌矿 ×8 |  |
| machine:v_pump | 取水机 | machine:m_assembler | 持有 water_pump_t0 ×1 |  |
| machine:v_boiler | 第一台锅炉 | machine:m_assembler | 持有 boiler_small_t0 或 boiler_brick_controller_t2 ×1 |  |
| machine:t_pipe | 运输管 | machine:a_brass_plate | 合成 pipe ×16 |  |
| machine:t_belt | 传送带 | machine:a_brass_plate、base:i_drive | 合成 传送带 ×16 |  |
| machine:t_buffer | 缓冲箱 | base:i_hopper | 合成 buffer_chest_t0 或 buffer_chest_t1 ×1 |  |
| machine:t_disposal | 弃料口 | base:i_gear | 合成 disposal_bin 或 disposal_sink ×1 |  |
| machine:g_scale | 第二套 | machine:m_assembler、machine:v_engine_mid | 持有 crusher ×2；合成 assembler ×2 |  |
| machine:g_steel | 钢板 | machine:m_press | 持有 plate_steel ×4 |  |
| machine:g_rotor | 铁叶轮（可选） | base:i_plate、base:i_rod | 合成 turbine_rotor_iron ×1 |  |
| machine:m_dust | 矿石多出一半 | machine:m_crusher | 持有 iron_dust ×8；持有 copper_dust ×8 |  |
| machine:m_drawer | 拉丝机 | machine:m_lathe | 合成 wire_drawer_t1 ×1 |  |
| machine:m_washer | 洗选机 | machine:m_crusher | 持有 washer_t1 ×1 |  |
| machine:m_assembler | 装配机 | machine:m_crusher、machine:m_press | 合成 assembler ×1 |  |
| machine:a_bronze | 青铜成批 | machine:a_alloyer、base:b_tin | 持有 ingot_bronze ×8 |  |
| machine:a_brass | 黄铜锭 | machine:a_alloyer、machine:a_zinc | 持有 ingot_brass ×8 |  |
| machine:a_solder | 焊料（可选） | machine:a_alloyer | 持有 ingot_solder ×4 |  |
| machine:v_brick | 砖砌锅炉 | machine:v_boiler | 持有 boiler_brick_controller_t2 ×1；持有 boiler_firebox_t2 ×1；持有 boiler_water_tank_t2 ×1 |  |
| machine:v_engine | 蒸汽机 | machine:v_boiler、machine:v_pump | 持有 steam_engine_t0 ×1 |  |
| machine:t_extract | 抽取节点 | machine:t_pipe、base:i_gear | 合成 part_extract_head ×1；合成 pipe_extractor ×1 |  |
| machine:t_sort | 分拣管 | machine:t_pipe | 合成 part_valve ×1；合成 pipe_sorter ×1 |  |
| machine:t_filter | 过滤节点 | machine:t_pipe、machine:m_drawer | 合成 part_mesh ×1；合成 pipe_filter ×1 |  |
| machine:t_arm | 机械臂 | machine:t_belt、base:i_linkage | 合成 机械臂 ×1 |  |
| machine:t_bigpipe | 宽口或封闭管（可选） | machine:t_pipe | 合成 pipe_wide_t0 或 pipe_sealed_t0 ×1 |  |
| machine:a_brass_plate | 黄铜板 | machine:a_brass、machine:m_press | 持有 plate_brass ×8 |  |
| machine:a_brass_rod | 黄铜杆 | machine:a_brass、machine:m_lathe | 持有 rod_brass ×4 |  |
| machine:a_brass_gear | 黄铜齿轮 | machine:a_brass、machine:m_former | 持有 gear_brass ×4 |  |
| machine:v_line | 架一根总轴 | machine:v_engine | 合成 传动轴 ×16；合成 齿轮箱 ×2 |  |
| machine:t_quarry | 采石机 | machine:t_arm | 合成 采石机 ×1 |  |
| machine:v_engine_mid | 中型蒸汽机 | machine:v_line | 持有 steam_engine_t1 ×1 |  |
| machine:v_engine_big | 大型蒸汽机 | machine:v_engine_mid | 持有 steam_engine_t2 ×1 |  |
