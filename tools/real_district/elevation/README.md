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

## 复核仍按宽度估高的建筑

第二次核对输入为上一批 810 栋汇总审计，以及上一批制作目录下的 `evidence` 和同版瓦片。工具重新执行制作端高度选择，按街区、轮廓编号和轮廓摘要锁定仍按宽度估高的记录。合并目录须与生产工作目录同级，制作端会读取合并后逐区文件。

香港、法国、德国和美国的资料应用同一多单体审查。官方单体大部分落在同一游戏轮廓内，合并后要求几何重合、各单体不被其他轮廓分占、各单体楼高一致。采用中位数，标记为估算。香港另用三维空间数据投影和地政图层相互核对连片楼体主体高度，要求两套表达都在同一高度带覆盖至少 80% 的游戏轮廓。两套资料同由一个部门发布，可能共用测绘成果。误差以底图单独留出的高度对照评估。

台湾白模按原数据实体索引取 `H`、`BUILD_GE` 和 `BUILD_RE`，验证顶底标高差与实体几何的垂直范围，再用白模底面做一对一匹配。白模解码所需的新增库只在制作阶段读取台湾三维快照。基准为城市模型中公开的相对高度，实际建筑的屋脊、小机房或改建时间可能与模型不同。

英国复核固定两级向内采样，同一高度带须占内部至少 85%、外层至少 75%，且在该区至少 8 个留出轮廓上比宽度估高的平均绝对误差低 20%。广东逐栋模型为独立来源的估算，需至少 5 个该区可比参考且误差低于宽度估高。每个拒绝项保留前轮原因和本轮候选结果。

获取台北快照、选择性抓取香港模型后，在独立目录运行：

```powershell
py -3.12 -B -m tools.real_district.elevation.taipei_snapshot $taipei
py -3.12 -B -m tools.real_district.elevation.hk_snapshot $hkModel --key $hkKey
py -3.12 -B -m tools.real_district.elevation.survey --tiles $tiles --prior-audit $priorAudit --previous-work $previousWork --vectors $vectors --raster $raster --taipei $taipei --hk-model $hkModel --cn-model $cnModel --output $output --audit $audit
```

`--cn-model` 可选。从公开发布的广东压缩包提取上述切片的 `shp`、`shx`、`dbf`、`prj` 和 `cpg`。在同目录登记 `cn-snapshot.json`，以扩展名为键、文件 SHA-256 为值。白模、香港模型及以上矢量资料缓存保留在仓库外。来源和使用条款见本目录 [SOURCES.md](SOURCES.md)。

## 续核 326 栋清单

以含 `sites` 与 `buildings` 的上轮汇总为输入，从既有补充证据和锁定瓦片重放。只有上轮宽度回退的编号、轮廓摘要和米数都对上的轮廓参与续核。合并后的证据供制作端原样读取，所有其他逐栋结果必须通过重放比对。

```powershell
py -3.12 -B -m tools.real_district.elevation.recheck fetch-paris $paris fr fr_tertre
py -3.12 -B -m tools.real_district.elevation.recheck fetch-paris-lidar $parisLidar fr fr_tertre
py -3.12 -B -m tools.real_district.elevation.recheck match --paris $paris --paris-lidar $parisLidar --baseline $audit428 --previous-work $previousWork --tiles $tiles --output $output
```

巴黎资料按现有一对一轮廓规则匹配。屋面高度取地表与地面相减后的中位数，要求位于发布方的最小值和最大值之间。每区至少 8 个留出参考，其平均绝对误差须比宽度估高低 20%。早期航测存在拆建或加层时差，结果标为估算。

Windows、Python 3.12 的两区核对采纳 3 栋。两区分别匹配了 42 和 55 个留出参考，平均绝对误差为 2.560 米和 3.007 米，宽度估高分别为 9.405 米和 8.145 米。输出目录下的 `evidence/` 包含 14 区完整叠加文件，`recheck.json` 和 `recheck.csv` 保留逐栋来源或拒绝原因。原始快照、审计、逐栋记录和生成物都保留在仓库外。

补查 2023 年 IGN 半米激光雷达，先锁定与原栅格对齐的米制小窗，再按两级内部屋面规则估高。两区分别匹配了 36 和 45 个留出参考，平均绝对误差为 2.721 米和 2.460 米，宽度估高分别为 9.250 米和 7.778 米。增补 1 栋没有巴黎规划机构匹配记录的小建筑，内层 12 个、外层 31 个像元全部位于同一高度带，屋面中位值 3.57 米，游戏楼高由 5 米改为 4 米。

香港激光雷达在离线使用前须锁定瓦片。 `list-lidar` 从官方索引列出查询窗内的 DSM 和 DTM 压缩包。按所列位置放好原始 ZIP，然后运行 `lock-lidar`。匹配时继续使用上轮锁定的 `hk`、`hk_saiyeungchoi` 地政矢量快照，便于辨别 2020 年之后改建或同一轮廓跨多栋造成的冲突。

```powershell
py -3.12 -B -m tools.real_district.elevation.recheck list-lidar $lidar hk_saiyeungchoi hk
py -3.12 -B -m tools.real_district.elevation.recheck lock-lidar $lidar hk_saiyeungchoi hk
py -3.12 -B -m tools.real_district.elevation.recheck match --paris $paris --paris-lidar $parisLidar --hk-lidar $lidar --hk-cadastre $vectorCache --baseline $audit428 --previous-work $previousWork --tiles $tiles --output $output
```

同一高度带须占屋面内部至少 85%、外层至少 75%，并通过原屋高工具的留出误差门槛。用覆盖目标至少 80% 的地政单体核对。如塔楼底部与裙房顶面高度相差至多 1 米，且两者在目标内的相交面积过半，可以用塔楼顶部减裙房基底核对。存在多个吻合解或高程差超出容差时保留宽度估高。结果仍记为估算。

旺角的 29 个留出对照上，误差由 34.759 米降至 7.727 米。稳定屋面首先选出 2 栋。其中一栋的激光雷达相对高度为 83.55 米，地政塔顶减裙房基底为 83.60 米，游戏楼高由 13 米改为 84 米。另一栋雷达与地政高差冲突，保留原估高。中环的 11 个留出对照上误差由 56.909 米降至 18.602 米，3 个通过屋面门槛的候选均缺少满足空间要求的地政对应或高程一致性。

原始底图层数另从建筑矢量对象读取，同一底图的署名见 [地区数据说明](../regions/SOURCES.md)。保存查询地址、源快照摘要与数据时间。仅采用一对一轮廓核对通过、没有显式米制高度的单层标签，并用独立半米相对高度栅格确认。内层至少 12 个像元，2.5 至 6.5 米范围须覆盖至少 85% 的内层和 80% 的外层像元。更强的高度依据优先，折算值与原估值相同的条目仅记入审计。将单层记录与 5 米换算值一同保留为低可信估算。

```powershell
py -3.12 -B -m tools.real_district.elevation.recheck fetch-osm $osmCache $audit428
py -3.12 -B -m tools.real_district.elevation.recheck match --paris $paris --paris-lidar $parisLidar --hk-lidar $lidar --hk-cadastre $vectorCache --osm $osmCache --baseline $audit428 --previous-work $previousWork --tiles $tiles --output $output
```

原始底图查得 9 栋有一对一匹配的高度或层数标签。巴黎一栋的单层记录通过雷达核对，游戏楼高由 9 米改为 5 米。塔桥唯一的米制标签为 5 米，其对应雷达区域中位数为 25.66 米，保留上轮估值。共得到 6 栋候选估算，另有 320 栋继续按宽度估高。

## 用实际入口筛选候选结果

将候选依据放入独立工作区，执行一次批量生成。把本轮每个街区最后一次成功生成的记录汇成清单，例如 `{"sites":[{"slug":"fr","data":"F:/work/fr/版本号/data"}]}`。基准与本轮清单都须覆盖同一批街区，保留两轮生成目录。使用以下命令将可交付的依据写入新目录。

```powershell
py -3.12 -B -m tools.real_district.elevation.guard --baseline $audit428 --replay $replay --source $output --output $delivery
```

工具核对基准文件摘要、逐栋轮廓和实际应用的估高依据，按建筑标识比较入口。新估高导致原入口消失时，从输出的 `evidence` 中剔除对应新增依据，并在 `rejections.json` 中保留原因和来源。请用筛选结果重新生成受影响的街区，再核对入口、实走和离屏画面。原始候选记录不变。

本轮巴黎小丘广场的一处候选取整后只有 3 米，生成时失去原入口。该处保留上轮估高，最终采用 5 栋新估算，321 栋仍按宽度估高。

## 以实际交付的 321 栋清单续核

以实际交付审计和证据目录为起点。候选地址和地物编号取自原始建筑对象，继续遵守一对一轮廓门槛。台北市使用执照只考虑有明确米数、层数和建筑面积的单体新建记录，要求建筑面积在当前唯一轮廓的 80% 至 120% 之间。市府白模中与许可高度同带的主楼屋面须覆盖轮廓至少 55%，高差容差为参考高度的 6%，下限 1.5 米，上限 3 米。

南头设计说明中的米数由制作方查对并记录。可在联网锁定前于同一缓存目录准备 `design-values.json`。文件的 `source` 是 [来源说明](SOURCES.md) 登记的项目说明网址，`published` 为发表日期，`facts` 按原始建筑对象（`way/编号` 或 `relation/编号`）列 `label`（设计编号）、`area_m2`（说明中的面积）与 `height_m`（米制高度）。模型只用资料中的米数，平面以当前底图轮廓为准。

中环双塔须共同覆盖轮廓至少 85%，塔顶高差不超过 2 米，每塔至少占轮廓 10%，相互重叠受限。核对两塔底面是否接近同一裙房顶面，再比较地政有效高差与半米扫描栅格。

```powershell
py -3.12 -B -m tools.real_district.elevation.recheck fetch-building-records $recordCache
py -3.12 -B -m tools.real_district.elevation.recheck match --building-records $recordCache --taipei $taipei --hk-lidar $lidar --hk-cadastre $vectorCache --baseline $audit326 --previous-work $previousWork --tiles $tiles --output $output
```

Windows、Python 3.12 本轮找到三个通过资料匹配的低可信候选。南头 5.73 米的设计记录按游戏米制重放为 6 米。西门町许可为 49.8 米，白模核对主体高度 49.79 米，重放为 50 米。中环地政双塔高差为 45.76 米，使用半米雷达屋面估高 43.53 米，重放为 44 米。其余 318 栋保留宽度估高。小面积许可、同一门牌的增建，以及同一轮廓内混杂的局部屋面高度均可在逐栋审计查看。

## 英国环境署分期雷达复核

英国原始 DSM 与 DTM 采用同一航次、同一网格的瓦片相减。2012 年归档使用 0.5 米瓦片，2020 年使用全国雷达计划 12 月 12 日航次的 1 米瓦片。每个街区的归档摘要锁同时记录原始建筑身份快照。生产回放与之前的宽度回退编号和轮廓摘要逐项核对。

- 通过 [环境署调查下载目录](https://environment.data.gov.uk/survey) 下载归档。使用目录返回的 `/tiles/collections/survey/<产品>/<年份>/<分辨率>/<格号>` 地址。格号包括 `TQ2580`、`TQ3080`（中心区）和 `TQ3075`、`TQ3080`（河畔）。2012 年产品为 `lidar_tiles_dsm`、`lidar_tiles_dtm`，分辨率字段为 `0.5`。2020 年产品为 `national_lidar_programme_dsm`、`national_lidar_programme_dtm`，分辨率字段为 `1`。每组文件按 `<年份>-<格号>-dsm.zip` 与 `<年份>-<格号>-dtm.zip` 命名。
- 河畔另需保存 [原始建筑对象](https://api.openstreetmap.org/api/0.6/way/24838681/full.json) 为 `way-24838681.json`。逐栋复核限定为本轮核实过现址身份的对象。见来源说明。
- 历史航次须有至少 8 个留出样本，平均绝对误差须不超过对应宽度基线的 80%。2020 年航次单独核对稳定屋面。两期屋面核心和外围覆盖率均须通过同一套稳定屋面条件。所有通过稳定性采样的屋面高度相差不得超过高度的 5%，下限 0.5 米，上限 1.5 米。
- 建筑轮廓交并比和双向覆盖均至少为 90%、轮廓质心相差至多 3 米。原始对象若另覆盖占其面积 10% 及以上的轮廓则保留宽度值。已查到较晚改造的建筑保留宽度值。采用值来自 2020 航次并记为低可信估算。餐馆在 2023 年加建，旧屋面记录会保留在审计中。

```powershell
py -3.12 -B -m tools.real_district.elevation.gb_lidar $gbLidar gb gb_towerbridge
py -3.12 -B -m tools.real_district.elevation.recheck match --baseline $baseline --previous-work $previousWork --tiles $tiles --gb-lidar $gbLidar --output $output
```
