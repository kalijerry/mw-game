# 舱段总装（machine:smart_orbitworks）

共 16 个任务。本文件由任务数据生成，不要手改。

| 任务 | 标题 | 前置 | 完成条件 | 奖励 |
| --- | --- | --- | --- | --- |
| machine:stw_panel | 舱段壁板 |  | 持有 station_panel ×4 | rod_titanium ×4 |
| machine:stw_fittings | 内装三样 | machine:stw_panel | 持有 pipe_run ×3；持有 equipment_rack ×4；持有 trim_panel ×6 | tube_titanium ×6 |
| machine:stw_welder | 架起环焊机 | machine:stw_panel | 放置 stw_ring_welder ×1 | station_panel ×4 |
| machine:stw_shell | 焊第一批舱壳 | machine:stw_welder | 持有 welded_shell ×4 | orb_ring ×2 |
| machine:stw_chamber | 关门试压 | machine:stw_shell | 放置 stw_leak_chamber ×1 | plate_titanium ×8 |
| machine:stw_tight | 过了保压的壳 | machine:stw_chamber | 持有 tight_shell ×3 | station_panel ×4 |
| machine:stw_sniff | 找到漏点 | machine:stw_tight | 持有 marked_shell ×1 | rod_titanium ×4 |
| machine:stw_batch | 一批十二节 | machine:stw_tight | 持有 tight_shell ×12；持有 orb_ring ×8 | control_board_t6 ×1 |
| machine:stw_patch | 补焊再试 | machine:stw_sniff | 机器产出 welded_shell ×5 | 经验 300 |
| machine:stw_heat_chamber | 架起热试验舱 | machine:stw_tight | 放置 stw_heat_chamber ×1 | control_board_t6 ×1 |
| machine:stw_heat | 热过一遍 | machine:stw_heat_chamber | 持有 heat_shell ×3 | station_panel ×4 |
| machine:stw_fit_bay | 架起内装台 | machine:stw_heat、machine:stw_fittings | 放置 stw_fit_bay ×1 | trim_panel ×4 |
| machine:stw_bench | 架起联试台 | machine:stw_heat | 放置 stw_system_bench ×1 | equipment_rack ×2 |
| machine:stw_general | 一节通用舱 | machine:stw_fit_bay | 持有 general_bay ×1 | pipe_run ×2 |
| machine:stw_offcuts | 边角料压回去 | machine:stw_general | 机器产出 trim_panel ×12 | 经验 300 |
| machine:stw_proven | 备四节合格舱 | machine:stw_general、machine:stw_bench | 持有 proven_bay ×4 | control_board_t6 ×1 |
