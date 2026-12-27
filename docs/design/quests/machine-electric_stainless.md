# 电气时代：不锈钢与电热（machine:electric_stainless）

共 16 个任务。本文件由任务数据生成，不要手改。

| 任务 | 标题 | 前置 | 完成条件 | 奖励 |
| --- | --- | --- | --- | --- |
| machine:chromite | 挖铬矿 |  | 持有 ore_chromium ×48 | coke ×16 |
| machine:ferrochrome | 铬铁 | machine:chromite | 持有 ferrochrome ×16 | coke ×16 |
| machine:ferronickel | 镍铁 |  | 持有 ferronickel ×16 | coke ×16 |
| machine:nichrome_wire | 镍铬丝 |  | 持有 wire_nichrome ×32 | brick ×8 |
| machine:crude_stainless | 熔粗钢水 | machine:ferrochrome、machine:ferronickel | 机器产出 molten_crude_stainless 4000 毫升 | ingot_steel ×16 |
| machine:ferro_stock | 铁合金备料（可选） | machine:ferrochrome | 交付 ferrochrome ×64 | coke ×32 |
| machine:heating_element | 电热元件 | machine:nichrome_wire | 持有 heating_element ×4 | wire_nichrome ×8 |
| machine:decarb | 吹氧脱碳 | machine:crude_stainless | 机器产出 molten_stainless 4000 毫升 | ferrochrome ×8 |
| machine:refining_slag | 精炼渣回铬 | machine:decarb | 持有 refining_slag ×8 | coke ×8 |
| machine:element_spares | 元件备件（可选） | machine:heating_element | 交付 heating_element ×16 | wire_nichrome ×16 |
| machine:stainless_ingot | 不锈钢锭 | machine:decarb | 持有 ingot_stainless ×16 | ingot_steel ×8 |
| machine:hot_strip | 热轧 | machine:stainless_ingot | 持有 stainless_strip ×16 | coke ×8 |
| machine:anneal | 退火 | machine:hot_strip | 持有 annealed_strip ×16 | coke ×8 |
| machine:pickle | 酸洗成板 | machine:anneal | 机器产出 plate_stainless ×32 | ingot_stainless ×8 |
| machine:plate_stock | 板材库存（可选） | machine:pickle | 交付 plate_stainless ×128 | ferronickel ×16 |
| machine:steel_towers | 耐蚀塔壁 | machine:pickle、machine:heating_element | 放置 tower_controller_t4 ×1 | plate_stainless ×8 |
