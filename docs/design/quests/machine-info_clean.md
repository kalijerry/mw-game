# 洁净车间与超纯水（machine:info_clean）

共 37 个任务。本文件由任务数据生成，不要手改。

| 任务 | 标题 | 前置 | 完成条件 | 奖励 |
| --- | --- | --- | --- | --- |
| machine:info_filter_t1 | 砂滤芯 | machine:ti_plate | 持有 filter_t1 ×4 | powder_resin ×2 |
| machine:info_fines_silicon | 碎晶分选 | machine:ti_plate | 持有 fines_silicon ×4 | wire ×2 |
| machine:water_room | 净水厂房 | machine:ti_plate | 放置 plant_terminal_water ×1；放置 plant_exhaust ×1 | gear_aluminum ×2 |
| machine:info_ion_fibre | 反渗透膜 | machine:info_filter_t1 | 持有 ion_fibre ×4 | powder_resin ×2 |
| machine:water_cabs | 水线配套 | machine:water_room | 放置 plant_power ×1；放置 plant_control ×1；放置 port_fluid_in_t1 ×1 | plate_titanium ×2 |
| machine:info_filter_t2 | 膜滤芯 | machine:info_ion_fibre | 持有 filter_t2 ×1 | lye ×2 |
| machine:info_ion_beads | 离子交换树脂 | machine:info_ion_fibre | 持有 ion_beads ×4 | wire ×2 |
| machine:soft_column | 软化柱 | machine:water_cabs、machine:info_filter_t1 | 放置 ion_softener ×1 | plate_titanium ×2 |
| machine:info_filter_t3 | 抛光滤芯 | machine:info_filter_t2、machine:info_ion_beads | 机器产出 filter_t3 ×1；持有 ion_beads ×1 | gear_aluminum ×2 |
| machine:info_scrubber | 新风净化器 | machine:info_filter_t2 | 持有 scrubber ×1 | wire ×2 |
| machine:info_water_soft | 软化水筒 | machine:soft_column | 持有 water_soft ×16 | wire ×2 |
| machine:membrane_column | 双架反渗透 | machine:info_water_soft、machine:info_filter_t2 | 放置 ion_membrane ×2 | plate_titanium ×2 |
| machine:air_screen | 进风预滤 | machine:info_scrubber、machine:info_smd_panel | 持有 scrubber ×1；持有 smd_panel ×1；持有 filter_t2 ×1 | gear_aluminum ×2 |
| machine:info_water_ro | 透过水筒 | machine:membrane_column、machine:info_water_soft | 持有 water_ro ×12 | lye ×2 |
| machine:water_reject | 接走浓水 | machine:membrane_column | 放置 port_fluid_out_t1 ×1；放置 water_settler_t4 ×1 | plate_titanium ×2 |
| machine:air_grade | 分区新风 | machine:air_screen、machine:fab_terminal | 放置 plant_filter_t2 ×1；放置 plant_exhaust ×1 | gear_aluminum ×2 |
| machine:water_slurry | 沉淀分泥 | machine:water_reject | 持有 water_sludge ×4 | plate_titanium ×2 |
| machine:water_aero | 曝气配平 | machine:water_reject | 放置 water_aerator_t4 ×2；放置 water_filter_t4 ×1 | plate_titanium ×2 |
| machine:exchange_column | 混床去离子 | machine:info_water_ro、machine:info_ion_beads | 放置 ion_exchange ×1 | plate_titanium ×2 |
| machine:air_people | 人流缓冲 | machine:air_grade | 放置 air_shower ×1；放置 cleanroom_wall ×4 | plate_titanium ×2 |
| machine:air_goods | 货流隔离 | machine:air_grade | 放置 port_item_in ×1；放置 port_item_out ×1；放置 plant_filter_t3 ×1 | plate_titanium ×2 |
| machine:rinse_start | 快洗分线 | machine:info_water_ro、machine:exposed | 放置 rinse_surface ×1 | plate_titanium ×2 |
| machine:info_water_di | 去离子水筒 | machine:exchange_column、machine:info_water_ro | 持有 water_di ×12 | salt ×2 |
| machine:water_press | 压滤减容 | machine:water_slurry | 放置 water_press_t4 ×1；持有 sludge_cake ×1 | plate_titanium ×2 |
| machine:rinse_scrap | 收集废晶 | machine:rinse_start | 持有 chip_g2 ×6；持有 fines_silicon ×2 | plate_titanium ×2 |
| machine:air_repair | 更换滤料（可选） | machine:air_people | 交付 filter_t1 ×4；交付 filter_t2 ×2；交付 filter_t3 ×1 | 经验 30 |
| machine:info_ion_spent | 失效树脂 | machine:info_water_di | 持有 ion_spent ×1 | salt ×2 |
| machine:polish_column | 抛光柱 | machine:info_water_di、machine:info_filter_t3 | 放置 ion_polish ×1 | plate_titanium ×2 |
| machine:rinse_ion_line | 去离子快洗 | machine:info_water_di、machine:rinse_start | 放置 rinse_ion ×1 | plate_titanium ×2 |
| machine:info_ion_clean | 洗脱树脂 | machine:info_ion_spent | 持有 ion_clean ×4 | lye ×2 |
| machine:info_water_up | 超纯水筒 | machine:polish_column、machine:info_water_di | 持有 water_up ×12 | 经验 30 |
| machine:water_regen | 树脂复活 | machine:info_ion_clean | 持有 ion_clean ×4；持有 lye ×1 | lye ×2 |
| machine:rinse_pure_line | 满收快洗 | machine:info_water_up、machine:air_goods、machine:air_people | 放置 rinse_pure ×1 | plate_titanium ×2 |
| machine:water_sample | 水样复核（可选） | machine:info_water_up | 交付 water_ro ×1；交付 water_di ×1；交付 water_up ×1 | 经验 30 |
| machine:water_stock | 交换床周转 | machine:water_regen | 持有 ion_spent ×4；持有 ion_beads ×4 | 经验 30 |
| machine:rinse_balance | 耗水核算 | machine:rinse_pure_line、machine:rinse_ion_line | 持有 water_up ×12；持有 wafer_g2 ×12 | 经验 30 |
| machine:water_supply | 快洗常供（可选） | machine:rinse_balance、machine:water_regen | 交付 water_up ×96；交付 ion_beads ×8 | 经验 30 |
