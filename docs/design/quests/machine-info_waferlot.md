# 信息时代：晶圆厂分选（machine:info_waferlot）

共 7 个任务。本文件由任务数据生成，不要手改。

| 任务 | 标题 | 前置 | 完成条件 | 奖励 |
| --- | --- | --- | --- | --- |
| machine:burn_in | 上老化炉 |  | 放置 burn_in_oven_t5 ×1 | ic_molded ×16 |
| machine:mask_clean | 掩模洗了再用 |  | 放置 mask_cleaner_t5 ×1；持有 photomask ×8 | mask_blank ×4 |
| machine:prime_chips | 分出优选芯片 | machine:burn_in | 放置 chip_sorter_t5 ×1；持有 ic_g2_prime ×16 | wire ×32 |
| machine:down_chips | 降级芯片别扔 | machine:prime_chips | 持有 ic_g2_down ×16 | plate_aluminum ×16 |
| machine:wafer_gauge | 先量再刻 |  | 放置 wafer_gauge_t5 ×1；放置 trim_etcher_t5 ×1；放置 resist_stripper_t5 ×1 | wafer_filmed ×8 |
| machine:two_layers | 一台机走两层 |  | 放置 layer_etcher_t5 ×1；持有 wafer_g2 ×8 | mask_blank ×4 |
| machine:mixed_bins | 几代芯片混线分级 |  | 放置 carrier_bonder_t6 ×1；持有 ic_g3_prime ×4 | lead_frame ×16 |
