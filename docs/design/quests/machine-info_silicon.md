# 单晶硅（machine:info_silicon）

共 10 个任务。本文件由任务数据生成，不要手改。

| 任务 | 标题 | 前置 | 完成条件 | 奖励 |
| --- | --- | --- | --- | --- |
| machine:si_raw | 工业硅 |  | 持有 raw_silicon ×8 | coke ×16 |
| machine:si_tcs | 提纯成多晶硅 | machine:si_distill | 持有 polysilicon ×2 | raw_silicon ×4 |
| machine:si_blend | 硅还原混料（可选） | machine:si_raw | 持有 mix_silicon_charge ×16 | coke ×16 |
| machine:si_distill | 氯硅烷精馏 | machine:si_raw | 机器产出 trichlorosilane 800 毫升 | 细沙 ×16 |
| machine:si_recycle | 回收四氯化硅 | machine:si_tcs | 持有 polysilicon ×16 | raw_silicon ×8 |
| machine:puller | 单晶炉 | machine:si_tcs | 放置 crystal_puller_t5 ×1 | polysilicon ×4 |
| machine:si_crucible | 熔几只坩埚 | machine:si_tcs | 持有 quartz_crucible ×8 | powder_quartz ×16 |
| machine:boule | 第一根晶锭 | machine:puller、machine:si_crucible | 交付 boule_silicon ×4 | polysilicon ×4 |
| machine:si_stock | 多晶硅验收 | machine:si_recycle | 交付 polysilicon ×64 | plate_titanium ×16 |
| machine:si_boule_stock | 晶锭库存 | machine:si_stock、machine:puller | 持有 boule_silicon ×64 | polysilicon ×8 |
