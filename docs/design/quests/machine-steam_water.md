# 锅炉与水汽（machine:steam_water）

共 15 个任务。本文件由任务数据生成，不要手改。

| 任务 | 标题 | 前置 | 完成条件 | 奖励 |
| --- | --- | --- | --- | --- |
| machine:w_salt | 软水用盐 | machine:v_boiler | 持有 salt ×32 | pipe ×8 |
| machine:w_softener | 软水器 | machine:w_salt | 放置 water_softener ×1 | salt ×8 |
| machine:w_soft | 第一批软水 | machine:w_softener | 机器产出 soft_water 16000 毫升 | iron_plate ×8 |
| machine:w_waste | 冲洗废水 | machine:w_softener | 放置 waste_disposer_t3 ×1 | pipe ×16 |
| machine:w_hpboiler | 高压锅炉 | machine:w_soft、machine:co_quench | 放置 hp_boiler ×1 | coke ×32 |
| machine:w_hpsteam | 高压汽 | machine:w_hpboiler | 机器产出 hp_steam 16000 毫升 | plate_brass ×8 |
| machine:w_hprun | 高压锅炉组 | machine:w_hpsteam | 放置 hp_boiler ×4；放置 water_softener ×2 | firebrick ×16 |
| machine:w_reduce | 减温减压 | machine:w_hpsteam | 放置 reducing_station ×1 | pipe ×8 |
| machine:w_tank | 蓄汽罐 | machine:w_hpsteam | 放置 steam_tank_t0 ×1 | pipe ×8 |
| machine:w_lowsteam | 低压供热 | machine:w_reduce | 机器产出 steam 64000 毫升 | iron_plate ×16 |
| machine:w_dryer | 蒸汽烘房 | machine:w_reduce、machine:rf_green | 放置 steam_dryer ×1 | green_fireclay_brick ×16 |
| machine:w_curing | 蒸养混凝土 | machine:w_dryer、machine:co_cement | 机器产出 concrete ×256 | cement ×16 |
| machine:w_drybrick | 烘干砖坯 | machine:w_dryer | 机器产出 dried_fireclay_brick ×64 | fireclay ×32 |
| machine:w_loop | 冷凝水闭环 | machine:w_dryer、machine:w_waste | 放置 steam_dryer ×2；持有 salt ×64 | salt ×32 |
| machine:w_brickline | 干坯成线 | machine:w_drybrick | 交付 dried_fireclay_brick ×128 | plate_brass ×16 |
