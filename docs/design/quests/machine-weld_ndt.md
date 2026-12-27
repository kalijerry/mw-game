# 电气时代：探伤与返修（machine:weld_ndt）

共 17 个任务。本文件由任务数据生成，不要手改。

| 任务 | 标题 | 前置 | 完成条件 | 奖励 |
| --- | --- | --- | --- | --- |
| machine:weld_sample | 抽检放行 | machine:weld_cold | 交付 welded_member ×16 | stick_electrode ×16 |
| machine:weld_ut | 超声查厚板 | machine:weld_anneal | 放置 weld_ut_t4 ×1 | prep_hot ×4 |
| machine:weld_dye | 着色查表面 | machine:weld_mig | 放置 weld_dye_t4 ×1 | 红色染料 ×4 |
| machine:weld_pipe_prep | 车管口 | machine:weld_hall | 放置 weld_pipe_beveler_t4 ×1 | pipe ×8 |
| machine:weld_gouge | 刨开补焊 | machine:weld_ut | 放置 weld_repair_thick_t4 ×1 | stick_electrode ×8 |
| machine:weld_thin_fix | 薄焊缝补焊 | machine:weld_dye | 放置 weld_repair_thin_t4 ×1 | welding_wire ×8 |
| machine:weld_tig | 氩弧焊管道 | machine:weld_pipe_prep、machine:weld_wire | 放置 weld_tig_t4 ×1 | prep_pipe ×4 |
| machine:weld_pressure | 一级承压焊缝 | machine:weld_gouge | 交付 pressure_weld ×14 | prep_hot ×8 |
| machine:weld_plate_out | 合格薄板焊件 | machine:weld_thin_fix | 交付 sound_plate ×14 | plate_steel ×16 |
| machine:weld_shield | 立铅屏 | machine:weld_tig | 放置 weld_lead_screen ×1 | plate_lead ×4 |
| machine:weld_rt | 射线查管道 | machine:weld_shield | 放置 weld_rt_t4 ×1 | prep_pipe ×4 |
| machine:weld_boiler | 焊一台高压锅炉 | machine:weld_pressure、machine:weld_pipe_out | 交付 hp_boiler ×1 | firebrick ×16 |
| machine:weld_pipe_fix | 管口返修 | machine:weld_rt | 放置 weld_repair_pipe_t4 ×1 | welding_wire ×8 |
| machine:weld_film_room | 胶片射线室 | machine:weld_rt | 放置 weld_film_t4 ×1 | xray_film ×4 |
| machine:weld_supply | 承压件常供 | machine:weld_boiler | 交付 pressure_weld ×56 | stick_electrode ×32 |
| machine:weld_pipe_out | 合格环焊管段 | machine:weld_pipe_fix | 交付 sound_pipe ×12 | pipe ×8 |
| machine:weld_film_run | 片子里的银 | machine:weld_film_room | 交付 powder_silver ×2 | powder_sulfur ×8 |
