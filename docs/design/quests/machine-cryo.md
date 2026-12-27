# 智能时代：低温与超导（machine:cryo）

共 20 个任务。本文件由任务数据生成，不要手改。

| 任务 | 标题 | 前置 | 完成条件 | 奖励 |
| --- | --- | --- | --- | --- |
| machine:helium_separator | 提氦塔 |  | 放置 helium_separator_t6 ×1 | plate_titanium ×8 |
| machine:nitrogen_liquefier | 液氮机组 |  | 放置 nitrogen_liquefier_t6 ×1 | linkage ×6 |
| machine:tape_coater | 镀膜机 |  | 放置 tape_coater_t6 ×1 | plate_nickel ×8 |
| machine:first_helium | 第一罐氦 | machine:helium_separator | 机器产出 helium 2000 毫升 | linkage ×4 |
| machine:hts_substrate | 金属基带 | machine:tape_coater | 持有 hts_substrate ×8 |  |
| machine:helium_loss | 跑掉的氦 | machine:first_helium | 机器产出 helium_spent 500 毫升 |  |
| machine:hts_buffer | 缓冲层 | machine:hts_substrate | 机器产出 hts_buffered ×8 | magnesium ×4 |
| machine:helium_purifier | 氦纯化 | machine:helium_loss | 放置 helium_purifier_t6 ×1 | plate_steel ×16 |
| machine:hts_film | 沉积超导层 | machine:hts_buffer | 机器产出 hts_film ×8 | 铜锭 ×16 |
| machine:oxygen_anneal | 充氧退火 | machine:hts_film | 放置 oxygen_anneal_t6 ×1 | plate_titanium ×4 |
| machine:hts_fast | 空气退火 | machine:oxygen_anneal | 机器产出 hts_annealed ×4 | plate_silver ×4 |
| machine:hts_slow | 纯氧慢退火 | machine:oxygen_anneal | 机器产出 hts_annealed_high ×4 | plate_silver ×4 |
| machine:hts_tape | 分切镀银 | machine:hts_fast | 持有 hts_tape ×32 |  |
| machine:tape_high | 高载流带材 | machine:hts_slow | 持有 hts_tape_high ×64 |  |
| machine:cable_ln2 | 液氮超导电缆 | machine:hts_tape、machine:nitrogen_liquefier | 放置 sc_cable_ln2_t6 ×1 | cryo_pipe ×16 |
| machine:tape_recovery | 边角回收 | machine:hts_tape | 机器产出 oxide_yttrium ×4 |  |
| machine:cable_lhe | 液氦超导电缆 | machine:tape_high、machine:first_helium | 放置 sc_cable_lhe_t6 ×1 | cryo_pipe_vacuum ×16 |
| machine:cable_run | 一段主干 | machine:cable_ln2 | 持有 sc_cable_ln2_t6 ×32 | cryo_pipe_vacuum ×8 |
| machine:magnet_from_tape | 超导磁体 | machine:tape_high、machine:helium_purifier | 持有 sc_magnet ×2 | control_board_t6 ×2 |
| machine:magnet_beam | 束线磁铁 | machine:magnet_from_tape | 机器产出 beam_quad ×4 |  |
