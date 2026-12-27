# 金属粉末（machine:additive_powder）

共 12 个任务。本文件由任务数据生成，不要手改。

| 任务 | 标题 | 前置 | 完成条件 | 奖励 |
| --- | --- | --- | --- | --- |
| machine:am_hall | 开增材车间 |  | 放置 plant_terminal_additive ×1 | plate_titanium ×8 |
| machine:am_box | 放手套箱 | machine:am_hall | 放置 am_inert_station ×1 | 玻璃 ×16 |
| machine:am_atom_ni | 镍合金雾化 | machine:am_box | 放置 am_atomizer_ni ×1 | superalloy_ingot ×8 |
| machine:am_atom_ti | 钛雾化 | machine:am_box | 放置 am_atomizer_ti ×1 | titanium_sponge ×8 |
| machine:am_atom_al | 铝雾化 | machine:am_box | 放置 am_atomizer_al ×1 | ingot_aluminum ×16 |
| machine:am_sieve_ni | 镍粉分级 | machine:am_atom_ni | 放置 am_sieve_ni ×1 | superalloy_ingot ×4 |
| machine:am_sieve_ti | 钛粉分级 | machine:am_atom_ti | 放置 am_sieve_ti ×1 | titanium_sponge ×4 |
| machine:am_sieve_al | 铝粉分级 | machine:am_atom_al | 放置 am_sieve_al ×1 | ingot_aluminum ×8 |
| machine:am_recover_ni | 回筛镍旧粉 | machine:am_sieve_ni | 放置 am_recover_ni ×1 | am_fine_ni ×8 |
| machine:am_blend | 新旧掺混 | machine:am_sieve_ni | 放置 am_blender_ni ×1 | am_coarse_ni ×8 |
| machine:am_recover_ti | 回筛钛旧粉 | machine:am_sieve_ti | 放置 am_recover_ti ×1 | am_fine_ti ×8 |
| machine:am_stock | 备一批细粉 | machine:am_sieve_ni | 交付 am_fine_ni ×32 | plate_titanium ×16 |
