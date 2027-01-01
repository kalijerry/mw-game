## 独立楼高资料署名

HK `hk_cadastre` — Building, Lands Department, Government of the Hong Kong Special Administrative Region, via the CSDI Portal. Intellectual property rights in the source data belong to the Government and relevant organisations. 逐栋轮廓经过匹配，顶底标高作差。[数据集](https://data.gov.hk/en-data/dataset/hk-landsd-openmap-landsd-building) · [CSDI 使用条款](https://portal.csdi.gov.hk/csdi-webpage/doc/TNC)

FR `fr_topography` — © Institut national de l’information géographique et forestière (IGN), BD TOPO®, v3，查询快照日期见离线核对报告。建筑轮廓与高度经离线筛选。[数据集](https://www.data.gouv.fr/datasets/bd-topo-r) · [Licence Ouverte 2.0](https://www.etalab.gouv.fr/licence-ouverte-open-licence/)

FR `fr_apur` — © Atelier parisien d’urbanisme (Apur), Emprises bâties (Paris). 采用公开建筑轮廓的 `H_MED`，即航测地表与地面相减后得到的屋面中位相对高度。快照日期见离线核对报告。保留数据署名与 ODbL 许可。[数据集](https://www.apur.org/fr/open-data-cartes/open-data/emprises-baties-paris-metropole-une-lecture-tissu-urbain) · [字段与测绘说明](https://www.apur.org/open_data/EMPRISE_BATIE_OD.pdf) · [ODbL 1.0](https://opendatacommons.org/licenses/odbl/1-0/)

FR `fr_ign_lidar_hd` — © Institut national de l’information géographique et forestière (IGN), MNH LiDAR HD. 巴黎选区的航测为 2023 年 3 月，栅格发行日期为 2025 年 6 月 6 日。由地表及地面栅格相减后发布半米相对高度，用于估算主体屋面。[数据集](https://www.data.gouv.fr/datasets/mnh-lidar-hd) · [Licence Ouverte 2.0](https://www.etalab.gouv.fr/licence-ouverte-open-licence/)

DE `de_city_roof_heights` — Senatsverwaltung für Stadtentwicklung, Bauen und Wohnen Berlin, Geoportal Berlin, Gebäudehöhen (Umweltatlas) 2022。建筑轮廓与屋脊高度经离线筛选。[数据集](https://gdi.berlin.de/geonetwork/srv/api/records/d8b0505d-f1a8-433b-a8e0-867f106cecb3) · [Datenlizenz Deutschland Zero 2.0](https://www.govdata.de/dl-de/zero-2-0)

US `us_city_footprints` — New York City Office of Technology and Innovation, Building Footprints，查询快照日期见离线核对报告。建筑轮廓与屋顶离地高度经离线筛选，英尺转换为米。[数据集](https://data.cityofnewyork.us/City-Government/Building-Footprints/5zhs-2jue/about_data) · [开放数据发布政策](https://www.nyc.gov/content/dam/nycgov/opendata/downloads/open-data-coordinators/NYC_OpenData_TechnicalStandardsManual.pdf#page=6)

GB `gb_lidar_1m` — Contains data supplied by UK Centre for Ecology & Hydrology. Barbedo, R.; Chambers, L.; Tso, C.M.; Cooper, H.; Smith, R.; Barr, A.; Samreen, F.; Brown, M.; Rudd, A.; Fry, M. (2026). Merged LiDAR based Digital Terrain Model (DTM) and Digital Surface Model (DSM) for England and Wales. NERC EDS Environmental Information Data Centre. Contains Environment Agency and Natural Resources Wales source data. 地表与地面栅格经裁切、相减和建筑内部采样，所得楼高为估算。[数据集](https://doi.org/10.5285/34443359-64c0-4909-9f27-bb5d47f1153f) · [Open Government Licence v3](https://eidc.ac.uk/licences/ogl/plain)

CN `cn_remote_2020` — Wanben Wu (2023). CNBH-10 m: A first Chinese building height at 10 m resolution, April 2023 update, Zenodo. 逐栋从 2020 年遥感栅格的有效内部像元取中位数，所得楼高为估算。[数据集](https://doi.org/10.5281/zenodo.7923866) · [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/)

TW `tw_city_permits` — 臺北市建築管理工程處，2026 年 10 月 5 日版《臺北市建築執照套繪圖》。从许可图选取与街区轮廓一致的地上层数。此開放資料依政府資料開放授權條款（Open Government Data License）進行公眾釋出，使用者於遵守本條款各項規定之前提下，得利用之。[資料集](https://data.gov.tw/dataset/151936) · [政府資料開放授權條款](https://data.gov.tw/license)

TW `tw_occupancy` — 臺北市建築管理工程處，《臺北市歷年使用執照摘要》。读取单体使用执照的建筑面积、层数与楼高，结合建筑地址、轮廓和城市白模核对，原始快照和审计留在制作端。[资料集](https://data.gov.tw/dataset/128203) · [政府資料開放授權條款](https://data.gov.tw/license)

TW `tw_city_model_2025` — 臺北市政府都市發展局，114 年版全市積木模型。市府歷史圖資展示系統提供免費介接，使用按其頁面公告。離線僅保留成交付物所需的高度數值與原始實體識別，白模幾何只供位置核對，無模型、貼圖或底圖一併發布。[歷史圖資展示系統](https://historygis.udd.gov.taipei/Urban/) · [白模介接文件](https://uddtp.gitbook.io/tpgis/ch6/6.2) · [都市發展局資料開放宣告](https://udd.gov.taipei/article/ngork7d)

HK `hk_roof_agreement` — Lands Department, Government of the Hong Kong Special Administrative Region, via the CSDI Portal, 3D Spatial Data. The Government owns the intellectual property rights in the source data. 统计建筑模型的平面投影及最高、最低点相对高差，再与同部门建筑物图层屋面高度核对。两套表达可能共用测绘成果，模型与图层的相符程度只支持屋面匹配。[数据接口和使用条款](https://portal.csdi.gov.hk/csdi-webpage/apidoc/3d-spatial-data-api)

HK `hk_cedd_2020` — LiDAR Data, Civil Engineering and Development Department, Government of the Hong Kong Special Administrative Region, via the CSDI Portal. Intellectual property rights in the source data belong to the Government and relevant organisations. 用 2020 年 0.5 米地表及地面栅格作差后估算稳定屋面，以地政图层独立核对。[瓦片索引及数据说明](https://portal.csdi.gov.hk/csdi-webpage/metadata/cedd_rcd_1629267205233_87895/html) · [CSDI 使用条款](https://portal.csdi.gov.hk/csdi-webpage/doc/TNC)

CN `cn_building_model` — Yecheng Zhang, Huimin Zhao and Ying Long, CMAB，公开处理版本，广东省 `processed_zhusanjiaoyi20220302_all` 切片。读取公开矢量轮廓和米制 `Height` 字段，数值来自估高模型。用旧版独立遥感栅格和底图已有高度核对。[处理版数据](https://doi.org/10.6084/m9.figshare.27992417) · [研究论文](https://doi.org/10.1038/s41597-025-04730-5) · [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/)

CN `cn_design_notes` — 都市实践发布的《城市策展与更新：深圳南头古城改造》及孟岩、林怡琳、饶恩辰发表于《时代建筑》2018 年第 3 期的《村/城重生：城市共生下的深圳南头实践》。引用公开设计事实中的建筑编号、面积和米制高度。对应轮廓和地址均沿用 [地区数据来源与 ODbL 署名](../regions/SOURCES.md)。[项目说明](https://www.archiposition.com/items/20180905045601) · [建筑记录](https://www.sohu.com/a/236768129_681890)

GB `gb_ea_multitemporal` — © Environment Agency copyright and/or database right 2019. All rights reserved.（LIDAR DSM Time Stamped Tiles）© Environment Agency copyright and/or database right 2020. All rights reserved.（LIDAR DTM Time Stamped Tiles）© Environment Agency copyright and/or database right 2022. All rights reserved.（National LIDAR Programme）。仅以两期稳定屋面采样估算高度，原始建筑对象用于核对轮廓和地址，归属见 [地区数据来源与 ODbL 署名](../regions/SOURCES.md)。老航测建筑地址见南华克议会 2011 年公开规划材料。餐馆的新屋面仅作排除旧数值的依据，来自项目施工方竣工说明。[2012 地表](https://www.data.gov.uk/dataset/d65c3dc2-56fb-4147-bca4-45dc78889ffc/lidar-dsm-time-stamped-tiles) · [2012 地面](https://www.data.gov.uk/dataset/8275e71e-1516-42a1-bb0c-4fa73807fe2b/lidar-dtm-time-stamped-tiles) · [全国雷达计划](https://www.data.gov.uk/dataset/f0db0249-f17b-4036-9e65-309148c97ce4/lidar-composite-dtm) · [开放政府许可 v3](https://www.nationalarchives.gov.uk/doc/open-government-licence/version/3/)
