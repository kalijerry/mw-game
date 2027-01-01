# 街区独立楼高依据

制作工具只处理上轮 `footprint_width` 轮廓。输入为两批街区锁、锁定的底图瓦片和上轮汇总审计。汇总审计登记逐区 `height-report.json` 的路径与摘要，迁移缓存时可以改路径，文件内容须和登记的摘要一致。工具离线重新提取轮廓，并核对历史编号及几何摘要。输出按街区和轮廓编号登记，可用作制作流程中的高度校正输入。

矢量来源要求交并比至少 0.68、两边各覆盖至少 72%，并限制质心差距。得分接近的多个来源，以及一个来源匹配两个目标的情况，都留在审计里。已知高度和保留区也参与排歧。TW 许可图仅采用与许可编号楼层后缀一致的显式地上层数字段。HK 使用同一垂直基准的顶部与底部标高差。FR 高度要求资料声明的垂直精度在 5 米以内。DE 采用市级屋脊高度。US 采用市级离地屋顶高度，英尺转换为米。此类官方字段记为 `documented`。仅有层数时由制作流程换算并标识 `floor_count`。

栅格候选保留来源分辨率，按小窗截取。GB 使用 1 米地表及地面高程差，依发布方说明从毫米换算为米。CN 使用 10 米遥感模型的 2020 年相对高度。单个像元至少 90% 位于轮廓采样区内。GB 对边界内缩半米，至少取 9 个内部像元。CN 至少取 3 个内部像元。两者均要求内部像元覆盖采样区的 35%，至少 90% 的纯像元具有有效高度，并限制十分位到九十分位的高差。通过时取中位数，记为 `estimate`，可能受拆建、植被和像元混合影响。

资格复核固定以 `footprint_sha256 % 5 == 0` 抽取已含底图高度的轮廓。报告给出独立来源与原宽度高度分别偏离底图参考的平均绝对误差和样本数。底图高度是比较参考，CN 在两窗没有通过空间与数据门槛的留出参考。CN 数据论文报告的全国验证 MAE 为 5.2 米，该数值不能外推到这两窗。[方法论文](https://doi.org/10.1016/j.rse.2023.113578)

## 复现

在仓库根目录运行。先安装 `tools/real_district/regions/requirements.txt`。使用 GB、CN 栅格或 TW 许可图时再安装本目录的 `requirements.txt`。新增依赖只用于制作端读取栅格与许可证轮廓，分别由 `grids.py`、`raster_review.py` 和 `permits.py` 使用。

```powershell
py -3.12 -m pip install -r tools/real_district/regions/requirements.txt -r tools/real_district/elevation/requirements.txt
py -3.12 -B -m tools.real_district.elevation fetch --cache $vectorCache hk hk_saiyeungchoi fr fr_tertre de de_brandenburg us us_dumbo tw tw_dihua
py -3.12 -B -m tools.real_district.elevation fetch-raster --cache $rasterCache cn cn_nantou gb gb_towerbridge
py -3.12 -B -m tools.real_district.elevation match --cache $vectorCache --raster-cache $rasterCache --tiles $tiles --prior-audit $priorAudit --output $evidence --audit $audit cn tw hk gb fr de us cn_nantou tw_dihua hk_saiyeungchoi gb_towerbridge fr_tertre de_brandenburg us_dumbo
```

`fetch` 和 `fetch-raster` 是显式联网步骤。缓存目录设在仓库外。HTTP 矢量快照记录窗口、每页请求地址、获取时间和原始字节摘要。离线匹配拒绝异常坐标、缺页或摘要变化。TW 使用同一许可图压缩包，借助投影小窗筛选，缓存保留下载地址和摘要。GB 从服务端带范围读出每区两个约 620 米宽切片，锁定切片摘要。CN 固定发布记录 7923866 的两个瓦片 `CNBH10m_X115Y23.tif`、`CNBH10m_X113Y23.tif`，核对发布方提供的文件摘要。遇下载限流可以从发布记录手工取得对应 GeoTIFF 放到同一缓存，再运行同一验证命令。重放须沿用原快照。重新联网获取可变公开接口时，使用新缓存，保留旧快照与审计。原始来源、街区生成物和审计都留在仓库外。

数据入口和条款见 [独立楼高资料署名](SOURCES.md)。GB 的地表及地面栅格使用[发布方文件清单](https://catalogue.ceh.ac.uk/datastore/eidchub/34443359-64c0-4909-9f27-bb5d47f1153f/)。CN 入口为[固定发布记录](https://zenodo.org/records/7923866)。

## 两批核对记录

Windows、Python 3.12，两批 14 区共 810 个原宽度轮廓。199 个通过，其中 151 个为官方高度或楼层记录，48 个为有空间门槛的栅格估算。余下 611 个继续由制作管线处理。

| 街区标识 | 原宽度回退 | 独立依据 | 剩余 |
| --- | ---: | ---: | ---: |
| `cn` | 61 | 21 | 40 |
| `cn_nantou` | 97 | 8 | 89 |
| `tw` | 57 | 3 | 54 |
| `tw_dihua` | 62 | 1 | 61 |
| `hk` | 196 | 53 | 143 |
| `hk_saiyeungchoi` | 53 | 22 | 31 |
| `gb` | 65 | 12 | 53 |
| `gb_towerbridge` | 32 | 7 | 25 |
| `fr` | 48 | 7 | 41 |
| `fr_tertre` | 92 | 44 | 48 |
| `de` | 24 | 16 | 8 |
| `de_brandenburg` | 10 | 2 | 8 |
| `us` | 7 | 1 | 6 |
| `us_dumbo` | 6 | 2 | 4 |

主要拒因为高密地区的来源单体边界与底图连片轮廓不一致、小楼无法取得足够内部像元，以及公开许可图缺失有效楼层。核对报告中，每个旧回退均有结果；矢量采纳还记录来源编号、匹配得分与竞争候选数，栅格采纳记录支持像元数和高度离散度。未纳入限制非商业用途的高度地图和需要另外许可的产权模型。
