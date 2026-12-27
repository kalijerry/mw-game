# 纳米碳（machine:nanocarbon）

共 14 个任务。本文件由任务数据生成，不要手改。

| 任务 | 标题 | 前置 | 完成条件 | 奖励 |
| --- | --- | --- | --- | --- |
| machine:nano_hall | 开纳米碳厂 |  | 放置 plant_terminal_nano ×1 | plate_titanium ×8 |
| machine:nano_cat_ni | 备镍催化剂床 | machine:nano_hall | 交付 nano_catalyst_ni ×32 | powder_nickel ×8 |
| machine:nano_short | 短管沉积 | machine:nano_cat_ni | 放置 nano_cvd_short_t6 ×1 | nano_catalyst_ni ×4 |
| machine:nano_long | 长管阵列炉 | machine:nano_hall | 放置 nano_cvd_long_t6 ×1 | nano_catalyst_fe ×4 |
| machine:nano_graphene | 石墨烯炉 | machine:nano_hall | 放置 nano_cvd_graphene_t6 ×1 | copper_foil ×16 |
| machine:nano_short_wash | 洗掉短管的渣 | machine:nano_short | 放置 nano_wash_short_t6 ×1 | powder_nickel ×4 |
| machine:nano_long_wash | 长管酸洗 | machine:nano_long | 放置 nano_wash_long_t6 ×1 | iron_dust ×8 |
| machine:nano_etch | 蚀掉铜箔 | machine:nano_graphene | 持有 graphene_sheet ×16 | copper_foil ×8 |
| machine:nano_filler | 导电填料 | machine:nano_short_wash | 持有 conductive_filler ×16 | plate_plastic ×8 |
| machine:nano_spin | 纺出长丝 | machine:nano_long_wash | 持有 nanotube_filament ×4 | nano_catalyst_fe ×8 |
| machine:nano_electrode | 石墨烯电芯 | machine:nano_etch | 持有 battery_cell ×4 | separator_film ×8 |
| machine:nano_sink | 石墨烯散热片 | machine:nano_etch | 持有 fission_heat_sink ×2 | copper_plate ×8 |
| machine:nano_cable | 填料线缆 | machine:nano_filler | 持有 cable_t6 ×2 | sheet_polyethylene ×4 |
| machine:nano_stock | 长丝存底 | machine:nano_spin | 交付 nanotube_filament ×32 | plate_titanium ×16 |
