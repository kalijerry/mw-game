# 耐火与炉衬（machine:refractory）

共 15 个任务。本文件由任务数据生成，不要手改。

| 任务 | 标题 | 前置 | 完成条件 | 奖励 |
| --- | --- | --- | --- | --- |
| machine:rf_fireclay | 耐火黏土 | machine:m_assembler | 持有 fireclay ×16 | 黏土 ×16 |
| machine:rf_grog | 烧熟料 | machine:rf_fireclay | 持有 grog ×16 | 煤块 ×16 |
| machine:rf_green | 压砖坯 | machine:rf_grog | 持有 green_fireclay_brick ×32 | grog ×8 |
| machine:rf_kiln | 耐火窑 | machine:rf_green | 放置 tunnel_kiln ×1 | green_fireclay_brick ×8 |
| machine:rf_firebrick | 黏土耐火砖 | machine:rf_kiln | 持有 firebrick ×64 | iron_plate ×8 |
| machine:rf_trade | 耐火砖供货 | machine:rf_firebrick | 交付 firebrick ×128 | 煤块 ×64 |
| machine:rf_silica_green | 硅砖坯 | machine:rf_firebrick | 持有 green_silica_brick ×32 | 石灰岩 ×8 |
| machine:rf_supply | 耗材口 | machine:rf_firebrick | 放置 port_supply ×1 | brick ×8 |
| machine:rf_silica | 硅砖 | machine:rf_silica_green、machine:co_oven | 持有 silica_brick ×32 | green_silica_brick ×8 |
| machine:rf_liner1 | 黏土炉衬 | machine:rf_supply | 持有 liner_t1 ×1 | refractory_brick ×8 |
| machine:rf_cleanfire | 净气烧硅砖 | machine:rf_silica、machine:co_scrub | 机器产出 silica_brick ×64 | green_silica_brick ×16 |
| machine:rf_exhaust | 接烟尘 | machine:rf_supply | 放置 port_exhaust ×1 | refractory_brick ×8 |
| machine:rf_magnesia | 煅镁砂 | machine:rf_kiln、machine:co_oven | 持有 magnesia ×16 | salt ×8 |
| machine:rf_magbrick | 焦油结镁砖 | machine:rf_magnesia | 持有 magnesia_brick ×24 | magnesia ×8 |
| machine:rf_liner3 | 镁砖炉衬 | machine:rf_magbrick、machine:rf_liner1、machine:rf_silica | 持有 liner_t3 ×1 | 经验 20 |
