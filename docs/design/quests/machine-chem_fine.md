# 精细化工（machine:chem_fine）

共 17 个任务。本文件由任务数据生成，不要手改。

| 任务 | 标题 | 前置 | 完成条件 | 奖励 |
| --- | --- | --- | --- | --- |
| machine:fine_nitration | 苯的硝化 | machine:make_nitric | 机器产出 nitration_mix 2000 毫升 | catalyst ×8 |
| machine:fine_blasting | 工业炸药 | machine:nitration | 机器产出 炸药 ×32 | nitro_compound ×8 |
| machine:fine_paint_base | 涂料基料 | machine:fine_dye_stock | 机器产出 paint_base 4000 毫升 | resin ×32 |
| machine:fine_emulsion | 银盐乳剂 | machine:fine_nitration | 机器产出 silver_emulsion 2000 毫升 | powder_silver ×4 |
| machine:fine_split | 分出硝基苯 | machine:fine_nitration | 放置 tower_controller_t3 ×1；机器产出 nitrobenzene 1000 毫升 | pipe ×16 |
| machine:fine_paint_white | 整批白漆 | machine:fine_paint_base | 机器产出 paint_white ×64 | 白色染料 ×16 |
| machine:fine_film | 射线胶片 | machine:fine_emulsion | 机器产出 xray_film ×32 | film_polyethylene ×16 |
| machine:fine_reduction | 还原出苯胺 | machine:fine_split | 机器产出 aniline 2000 毫升 | catalyst ×8 |
| machine:fine_paint_switch | 换色要洗缸 | machine:fine_paint_white | 机器产出 paint_red ×64；机器产出 paint_blue ×64 | resin ×32 |
| machine:fine_fixer | 定影液 | machine:fine_film | 机器产出 fixer 4000 毫升 | powder_sulfur ×16 |
| machine:fine_yellow | 合成黄染料 | machine:fine_reduction | 机器产出 黄色染料 ×32 | paint_white ×8 |
| machine:fine_sulfonation | 苯胺磺化 | machine:fine_reduction | 机器产出 sulfonated_liquor 2000 毫升 | powder_sulfur ×32 |
| machine:fine_blue | 硫化蓝 | machine:fine_reduction | 机器产出 蓝色染料 ×32 | 硫磺 ×16 |
| machine:fine_paint_stock | 涂料备货 | machine:fine_paint_switch | 交付 paint_black ×64；交付 paint_yellow ×64 | 黄色染料 ×16 |
| machine:fine_red | 合成红染料 | machine:fine_sulfonation | 机器产出 红色染料 ×32 | paint_white ×8 |
| machine:fine_orange | 合成橙染料 | machine:fine_sulfonation | 机器产出 橙色染料 ×32 | paint_white ×8 |
| machine:fine_dye_stock | 染料供货（可选） | machine:fine_yellow | 交付 黄色染料 ×64 | catalyst ×8 |
