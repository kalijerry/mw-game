# 工业核心：各座工厂的专用条目

[详细内容清单](content.md) 的分册，约定同那一篇。按厂分节，每座厂一节。厂房怎么围合、什么条件开工见 [电路篇](circuits.md) 第 2 节。数值都是暂定。

## 17 电池厂

信息时代的厂。进料是镍粉、锂盐、石墨粉、铝板、铜板、隔膜、钢板和石脑油，出二级电池组，八个电池组装一个二级储能柜。锂盐由黏土离心分出；石墨粉用焦炭粉碎，或用煤粉慢做；隔膜用塑料板，或用布慢做。

| id | 名称 | 档位 | 一句话作用 | 来源篇 |
| --- | --- | --- | --- | --- |
| base:plant_terminal_battery | 电池厂房终端 | — | 围合厂房的终端，洁净和排风达标就开工 | circuits |
| base:battery_mixer_t5 | 搅拌釜 | t5 | 厂房内工位，镍粉、锂盐和石墨粉搅成电极浆料 | circuits |
| base:battery_coater_t5 | 涂布头 | t5 | 厂房内工位，浆料涂上铝箔铜箔成湿极卷 | circuits |
| base:battery_dryer_t5 | 烘干段 | t5 | 厂房内工位，把湿极卷烘干成极卷 | circuits |
| base:battery_calender_t5 | 辊压机 | t5 | 厂房内设备，把极卷压实 | circuits |
| base:battery_slitter_t5 | 分切机 | t5 | 厂房内设备，宽极卷切成窄极片 | circuits |
| base:battery_winder_t5 | 卷绕机 | t5 | 厂房内设备，极片夹隔膜卷成卷芯 | circuits |
| base:battery_filler_t5 | 注液机 | t5 | 厂房内设备，卷芯装壳注入电解液 | circuits |
| base:battery_formation_t5 | 化成架 | t5 | 厂房内设备，成批充放电分容 | circuits |
| base:battery_packer_t5 | 成组线 | t5 | 厂房内设备，八只电芯装成一个电池组 | circuits |
| base:lithium_salt | 锂盐 | — | 黏土里分出的锂料，配正极和电解液 | circuits |
| base:graphite_powder | 石墨粉 | — | 焦炭或煤粉做的负极料 | circuits |
| base:separator_film | 隔膜 | — | 塑料板或布做的电芯隔层 | circuits |
| base:electrode_slurry | 电极浆料 | — | 涂布用的浆料 | circuits |
| base:wet_coil | 湿极卷 | — | 刚涂上浆料、还没烘干的宽极卷 | circuits |
| base:electrode_coil | 涂布极卷 | — | 涂好烘干的宽极卷 | circuits |
| base:pressed_coil | 辊压极卷 | — | 压实后的极卷 | circuits |
| base:electrode_strip | 极片 | — | 分切好的窄极片 | circuits |
| base:cell_core | 卷芯 | — | 极片和隔膜卷成的芯 | circuits |
| base:green_cell | 待化成电芯 | — | 注好液、还没充过电的电芯 | circuits |
| base:battery_cell | 动力电芯 | — | 化成分容合格的电芯 | circuits |

## 18 汽车厂

电气时代的厂。钢板冲压、焊接、喷漆、烘干成车身段；发动机、车轮和载具核心各有一条分装线，也可以把手工做的直接送进厂；三条总装线分别下线小车、卡车和工程车。总装的用料从 `mw-vehicle-plan` 的图纸现算：木板、铁块、铜块每 8 格合一段车身（零头进一），玻璃、发动机、车轮和核心照图纸的件数，所以图纸改了这里自动跟着变。橡胶板和白涂料由炼化厂支线大量供应，也可以用树脂加煤粉、树脂加白染料慢做；一级电池组用铅板和铜板做，或由一个二级电池组拆成四个。

| id | 名称 | 档位 | 一句话作用 | 来源篇 |
| --- | --- | --- | --- | --- |
| base:plant_terminal_car | 汽车厂房终端 | — | 围合厂房的终端，洁净和排风达标就开工 | circuits |
| base:car_press_t4 | 冲压工位 | t4 | 冲压线的一个工位，大压机把钢板压成车身冲压件 | circuits |
| base:car_welder_t4 | 焊装工位 | t4 | 焊装线的一个工位，机器人把冲压件焊成白车身段 | circuits |
| base:car_sprayer_t4 | 喷涂工位 | t4 | 喷涂室的一段，给白车身段喷漆 | circuits |
| base:car_oven_t4 | 烘干段 | t4 | 烘干炉的一段，成批烘干漆面 | circuits |
| base:car_engine_line_t4 | 动力装配工位 | t4 | 动力分装线的一个工位，钢板、铜板和黄铜齿轮装成发动机 | circuits |
| base:car_tyre_press_t4 | 车轮硫化工位 | t4 | 车轮分装线的一个工位，橡胶板和钢板压成车轮 | circuits |
| base:car_dash_line_t4 | 驾驶舱工位 | t4 | 驾驶舱分装线的一个工位，控制板、电池组和塑料板装成载具核心 | circuits |
| base:car_final_t4 | 小车总装工位 | t4 | 小车总装线的一个工位，总装并下线整车小车 | circuits |
| base:truck_final_t4 | 卡车总装工位 | t4 | 卡车总装线的一个工位，总装并下线整车卡车 | circuits |
| base:digger_final_t4 | 工程车总装工位 | t4 | 工程车总装线的一个工位，总装并下线整车工程车 | circuits |
| base:body_panel | 车身冲压件 | — | 钢板压出的车身板件 | circuits |
| base:body_frame | 白车身段 | — | 焊好、还没上漆的一段车身 | circuits |
| base:body_wet | 湿漆车身段 | — | 刚喷好漆、等着烘干的一段车身 | circuits |
| base:body_painted | 漆面车身段 | — | 烘干好、可以总装的一段车身 | circuits |

## 19 设备配套组件

厂房里的大设备由几种独立方块挨着拼成，没有哪一块代表整台。干活的是工位，摆几个就有几倍产量；配套各厂共用，每台最多带四个工位，挨着的两组自动并成一组。缺配套的工位停着，页面说清缺哪样。

| id | 名称 | 档位 | 一句话作用 | 来源篇 |
| --- | --- | --- | --- | --- |
| base:plant_control | 控制柜 | — | 设备的配套组件，挨着工位放，每台带四个工位 | circuits |
| base:plant_power | 配电柜 | — | 设备的配套组件，挨着工位放，每台带四个工位 | circuits |
| base:plant_loader | 上下料台 | — | 设备的配套组件，挨着工位放，每台带四个工位 | circuits |
| base:plant_furnace | 加热炉 | — | 设备的配套组件，挨着工位放，每台带四个工位 | circuits |
| base:plant_cooler | 冷凝器 | — | 设备的配套组件，挨着工位放，每台带四个工位 | circuits |
| base:plant_pump | 泵组 | — | 设备的配套组件，挨着工位放，每台带四个工位 | circuits |

## 20 大型钢铁厂的中间料

大型钢铁厂的设备拆成十种组件，一件一道工序，由中间料串起来。混合铁水、粗钢水和荒煤气是流体，只在厂里流转；下面两样是物品。

| id | 名称 | 档位 | 一句话作用 | 来源篇 |
| --- | --- | --- | --- | --- |
| base:furnace_burden | 高炉炉料 | — | 按比例配好的矿和焦，从高炉顶上加进去 | circuits |
| base:hot_slab | 红热板坯 | — | 连铸机拉出来、还没切断的板坯 | circuits |

## 21 铝厂

电气时代的厂。铝土矿加碱块和水溶出、分解、焙烧成氧化铝，电解成铝水，连续铸成铝锭，再轧成铝板、轧成铝箔、挤成铝杆和铝型材。阳极用焦炭。电解是最费电的一段。碱块由装配机拿石灰石和木炭烧制。焦炭主要来自钢铁厂焦炉，也能用装配机拿煤慢慢焖。中间产物都留在厂里，出厂的是铝板、铝箔、铝杆和铝型材。电解车间要排风。

| id | 名称 | 档位 | 一句话作用 | 来源篇 |
| --- | --- | --- | --- | --- |
| base:plant_terminal_alum | 铝厂房终端 | — | 围合厂房的终端，排风够了就开工 | circuits |
| base:alum_digester_t4 | 溶出槽 | t4 | 厂房内设备，铝土矿加碱块和水溶出铝酸钠浆 | circuits |
| base:alum_precipitator_t4 | 分解槽 | t4 | 厂房内设备，铝酸钠浆分解出氢氧化铝 | circuits |
| base:alum_calciner_t4 | 焙烧窑 | t4 | 厂房内设备，氢氧化铝焙烧成氧化铝 | circuits |
| base:alum_cell_t4 | 铝电解槽 | t4 | 厂房内设备，氧化铝用焦炭做阳极电解出铝水 | circuits |
| base:alum_caster_t4 | 铝铸锭机 | t4 | 厂房内设备，铝水连续铸成铝锭 | circuits |
| base:alum_mill_t4 | 铝轧机 | t4 | 厂房内设备，铝锭轧成铝板 | circuits |
| base:alum_press_t4 | 铝挤压机 | t4 | 厂房内设备，铝锭挤成铝杆 | circuits |
| base:alum_foil_mill_t4 | 铝箔轧机 | t4 | 厂房内设备，铝锭轧成铝箔 | circuits |
| base:alum_profile_press_t4 | 铝型材挤压机 | t4 | 厂房内设备，铝锭挤成铝型材 | circuits |
| base:lye | 碱块 | — | 石灰石和木炭烧制的强碱块，溶出铝土矿用 | circuits |
| base:alum_liquor | 铝酸钠浆 | — | 铝土矿溶进碱液后的浆料 | circuits |
| base:alum_hydroxide | 氢氧化铝 | — | 分解槽里析出的白色沉淀 | circuits |
| base:alumina | 氧化铝 | — | 送进电解槽的白色粉料 | circuits |
| base:foil_aluminum | 铝箔 | — | 电池极片涂布用的薄铝箔 | circuits |
| base:profile_aluminum | 铝型材 | — | 截面带筋的结构用铝材 | circuits |

## 22 玻璃厂

细沙、纯碱和石灰岩烧成玻璃。纯碱是厂里用石灰岩和煤慢慢烧的。车间级只有纯碱窑和小熔窑；厂房级是一条浮法线：配料、熔化、锡槽、退火、切割、钢化，另有研磨机出基板玻璃。钢化出的就是汽车厂和建筑用的玻璃。长设备按段拼装，同一段多放几台就多几份产能；每段要挨着配套组件（见上一节）才开工。

| id | 名称 | 档位 | 一句话作用 | 来源篇 |
| --- | --- | --- | --- | --- |
| base:plant_terminal_glass | 玻璃厂房终端 | — | 围合厂房的终端，排风达标就开工 | circuits |
| base:glass_soda_kiln_t3 | 纯碱窑 | t3 | 厂房内设备，石灰岩和煤慢慢烧成纯碱 | circuits |
| base:glass_pot_kiln_t3 | 小熔窑 | t3 | 厂房内设备，车间级熔窑，细沙加纯碱直接出玻璃块 | circuits |
| base:glass_batcher_t4 | 配料塔 | t4 | 厂房内设备，细沙、纯碱和石灰岩配成料 | circuits |
| base:glass_melter_t4 | 熔窑熔化段 | t4 | 厂房内设备，配合料烧成玻璃液料团 | circuits |
| base:glass_float_bath_t4 | 锡槽段 | t4 | 厂房内设备，料团在锡面上摊平成玻璃带 | circuits |
| base:glass_lehr_t4 | 退火窑段 | t4 | 厂房内设备，玻璃带缓慢降温成原片 | circuits |
| base:glass_cutter_t4 | 切割机 | t4 | 厂房内设备，原片裁成料片 | circuits |
| base:glass_temperer_t4 | 钢化炉 | t4 | 厂房内设备，料片加热急冷成能用的玻璃 | circuits |
| base:glass_polisher_t4 | 研磨机 | t4 | 厂房内设备，原片研磨成基板玻璃 | circuits |
| base:soda_ash | 纯碱 | — | 石灰岩烧出的助熔料 | circuits |
| base:glass_batch | 玻璃配合料 | — | 配好、等着进熔窑的料 | circuits |
| base:glass_gob | 玻璃料团 | — | 熔好的玻璃料 | circuits |
| base:glass_ribbon | 浮法玻璃带 | — | 锡槽里摊平的玻璃 | circuits |
| base:glass_sheet | 玻璃原片 | — | 退火好的大片玻璃 | circuits |
| base:glass_blank | 玻璃料片 | — | 裁好、还没钢化的玻璃 | circuits |
| base:substrate_glass | 基板玻璃 | — | 磨得极平的薄玻璃 | circuits |

## 24 造船厂

电气时代的厂。钢板切割、分段焊接、涂装，再吊进船坞合拢成整条船体，最后在舾装码头装机下线。合拢和舾装的用料从 `mw-vehicle-plan` 的船图纸现算：结构方块每 8 格合一个涂装分段（零头进一），发动机、螺旋桨、舵和核心照图纸件数。发动机和核心由汽车厂供应，也可以用手工做的。

| id | 名称 | 档位 | 一句话作用 | 来源篇 |
| --- | --- | --- | --- | --- |
| base:plant_terminal_ship | 造船厂终端 | — | 围合厂房的终端，排风达标就开工 | circuits |
| base:ship_cutter_t4 | 钢板切割工位 | t4 | 切割线的一个工位，割炬把钢板切成船体板 | circuits |
| base:ship_welder_t4 | 分段焊接工位 | t4 | 分段焊接线的一个工位，把船体板焊成船体分段 | circuits |
| base:ship_sprayer_t4 | 分段涂装房 | t4 | 涂装线的一间，给船体分段喷漆并烘干 | circuits |
| base:ship_screw_t4 | 螺旋桨加工工位 | t4 | 铜板铸成并磨好螺旋桨 | circuits |
| base:ship_rudder_t4 | 舵叶工位 | t4 | 钢板焊成舵叶 | circuits |
| base:ship_dock_t4 | 船坞合拢工位 | t4 | 干船坞的一段，龙门吊把分段吊到龙骨墩上合拢成船体 | circuits |
| base:ship_outfit_t4 | 舾装工位 | t4 | 舾装码头的一段，装上发动机、螺旋桨、舵和核心，下线整船 | circuits |
| base:hull_plate | 船体板 | — | 切好形状的厚钢板 | circuits |
| base:hull_block | 船体分段 | — | 焊好、还没涂装的一段船体 | circuits |
| base:hull_painted | 涂装分段 | — | 喷好漆、可以吊进船坞的一段船体 | circuits |
| base:hull_joined | 合拢船体 | — | 坞内合拢好、等着舾装的整条船体 | circuits |

## 25 配套港口

电气时代的长途货运。水边摆调度台和岸桥，隔海再摆一套，两座调度台设成同一个航线号就通航，一艘货船来回跑。管道把货送进调度台、从对岸的调度台取走；岸桥一箱 64 件，台数越多装卸越快。站在码头上面朝水面放岸桥，大梁就伸到水上；船靠在大梁下面，从脚下往外第 28 格附近要有水。货船按航线转弯开，单机和联机画的是同一条路。样板在 `tools/gen_campus_port.py`。规则归 `mw-sea-lane`，认方块和配对归 `mw-mod-seaport`。

| id | 名称 | 档位 | 一句话作用 | 来源篇 |
| --- | --- | --- | --- | --- |
| base:dock_office_t4 | 港口调度台 | t4 | 管一个泊位：设航线号，收发货物，指挥附近的岸桥 | circuits |
| base:quay_crane_t4 | 岸桥 | t4 | 架在码头边，一箱一箱装船卸船；一个泊位可以多摆几台 | circuits |

## 26 电路板与贴片厂

电气时代的厂。铜箔和树脂板进，控制板和主板出；铜箔正路来自铜厂，压延机是慢速替代。

| id | 名称 | 档位 | 一句话作用 | 来源篇 |
| --- | --- | --- | --- | --- |
| base:plant_terminal_pcb | 电路板厂终端 | — | 围合厂房的终端，洁净和排风达标就开工 | circuits |
| base:pcb_foil_mill_t4 | 铜箔压延机 | t4 | 厂房内设备，铜板慢慢压成铜箔，没有铜厂时用 | circuits |
| base:pcb_press_t4 | 层压机 | t4 | 厂房内设备，铜箔和树脂板热压成覆铜基板 | circuits |
| base:pcb_drill_t4 | 数控钻床 | t4 | 厂房内设备，给基板成排钻孔 | circuits |
| base:pcb_etcher_t4 | 蚀刻线 | t4 | 厂房内设备，硫液蚀掉多余的铜，留下线路 | circuits |
| base:pcb_printer_t4 | 丝印机 | t4 | 厂房内设备，刷上阻焊层 | circuits |
| base:pcb_mounter_t4 | 贴片机 | t4 | 厂房内设备，把元件贴到板上 | circuits |
| base:pcb_reflow_t4 | 回流焊炉 | t4 | 厂房内设备，过炉熔锡焊牢 | circuits |
| base:pcb_tester_t4 | 光学检测台 | t4 | 厂房内设备，检测合格后出控制板 | circuits |
| base:pcb_mounter_t5 | 芯片贴装机 | t5 | 厂房内设备，焊好的板翻面贴上成品芯片 | circuits |
| base:pcb_tester_t5 | 飞针测试台 | t5 | 厂房内设备，通电测试后出主板 | circuits |
| base:pcb_laminate | 覆铜基板 | — | 压合好、还没加工的板 | circuits |
| base:pcb_drilled | 钻孔基板 | — | 钻好孔的基板 | circuits |
| base:pcb_etched | 蚀刻线路板 | — | 蚀出线路的裸板 | circuits |
| base:pcb_masked | 阻焊线路板 | — | 刷好阻焊层、等着贴片 | circuits |
| base:pcb_mounted | 贴片线路板 | — | 元件贴好、等着过炉 | circuits |
| base:pcb_soldered | 焊接线路板 | — | 过完炉的单面板 | circuits |
| base:pcb_chipped | 芯片主板半成品 | — | 背面贴好芯片、等着测试 | circuits |

## 27 净水厂

信息时代的配套厂。半导体厂的清洗台每洗一批出 200 毫升废水：厂里没有接收它的出料口时直接排走，不耽误清洗；接了出料口就能收集起来送到净水厂。废水先沉淀，再曝气，最后过滤成可以回用的蒸馏水，沿途的污泥压成泥饼，送进大型焚烧炉发电。惰性废液走蒸发器，同样收回蒸馏水。样板在 `tools/gen_campus_water.py`，小车间和大厂房各有一张图纸。数值都是暂定。

设备和污泥登记在 `crates/mw-content/src/waterworks_items.rs`，三种水登记在流体表：

- 净水厂房终端（`plant_terminal_water`）：围合厂房的终端，排风达标就开工。
- 沉淀池（`water_settler_t4`）：圆形沉淀池，刮泥桥慢慢转，把废水里的泥沉到池底。
- 曝气池（`water_aerator_t4`）：曝气池，鼓风打碎水面，分解溶在水里的脏东西。
- 过滤罐组（`water_filter_t4`）：装焦炭的过滤罐，把处理水滤成蒸馏水。
- 污泥压滤机（`water_press_t4`）：把污泥压干成泥饼。
- 废液蒸发塔（`water_evaporator_t4`）：把惰性废液蒸干，收回蒸馏水，剩下污泥。
- 废水（`waste_water`）：清洗台用过的脏水。
- 上清水（`settled_water`）：沉淀过、还要曝气的水。
- 处理水（`treated_water`）：曝气过、还要过滤的水。
- 污泥（`water_sludge`）：沉淀和曝气留下的湿泥。
- 泥饼（`sludge_cake`）：压干的污泥，焚烧炉的燃料，热值 200/份。

## 28 光伏厂

信息时代起的能源厂，把沙做成光伏板。沙和焦炭铸成多晶硅锭，线切成片，扩散出结，印上银电极，再和玻璃、铝板层压成一级光伏板。六档多一道镀减反膜，栅线更细，用两层玻璃压成三级光伏板。铸锭比拉单晶粗，一炉出得多，片子便宜，但不能代替晶圆厂要的单晶。厂房要洁净度 60 和排风。样板在 `tools/gen_campus_solar.py`，小车间和大厂房各有一张图纸，厂房屋顶和地面电站铺着真的光伏板，电存进电池方阵。数值都是暂定。

设备和中间料登记在 `crates/mw-content/src/photovoltaic_items.rs`：

- 光伏厂终端（`plant_terminal_solar`）：围合厂房的终端，洁净度和排风达标就开工。
- 硅料铸锭炉（`pv_caster_t5`）：把沙和焦炭熔铸成多晶硅锭。
- 硅片线切机（`pv_saw_t5`）：一根硅锭切成 36 片太阳能晶片。
- 扩散炉管组（`pv_diffuser_t5`）：通氧加热，做出发电的结。
- 电极丝印机（`pv_printer_t5`）：印上银电极，得到光伏电池片。
- 组件层压机（`pv_laminator_t5`）：电池片夹进玻璃和铝板，压成一级光伏板。
- 减反膜镀膜机（`pv_coater_t6`）：通氢镀一层减反膜。
- 细栅丝印机（`pv_printer_t6`）：印更细的栅线，得到高效电池片。
- 双玻层压机（`pv_laminator_t6`）：两层玻璃夹住高效电池片，压成三级光伏板。
- 多晶硅锭（`silicon_brick`）：铸锭炉的产物，切片用。
- 扩散硅片（`pv_junction`）：做好结、还没有电极的片子，两条线共用。
- 光伏电池片（`pv_cell`）：常规线的电池片。
- 镀膜硅片（`pv_junction_coated`）：镀过减反膜的扩散硅片。
- 高效电池片（`pv_cell_fine`）：高效线的电池片。

## 29 立体仓库

操作台、堆垛机和高位货架拼成的仓库。堆垛机背后是一条最长 48 格的巷道，两侧紧挨着、最高 12 层的货架归它，容量按货架数算（每格 256 件，暂定）。

| id | 名称 | 档位 | 一句话作用 | 来源篇 |
| --- | --- | --- | --- | --- |
| base:warehouse_desk_t4 | 立体仓库操作台 | t4 | 货从这里进出仓库，也在这里下发货单 | circuits |
| base:stacker_crane_t4 | 堆垛机 | t4 | 沿背后的巷道一趟一趟存取货架 | circuits |
| base:high_rack_t4 | 高位货架 | t4 | 巷道两侧的一格货位 | circuits |

## 30 飞机厂

电气时代起的整机厂，造出来的就是能飞的方块飞机（`vehicle_kit_plane`）。铝板拉成蒙皮，和铝杆铆成机身段，喷漆后合拢成机体，再装上机翼、尾舵、螺旋桨、陀螺仪、发动机、车轮、玻璃和核心，拴住试过车才下线。合拢和总装的用料从飞机图纸现算，图纸改了用料跟着变。机翼、尾舵、螺旋桨和陀螺仪厂里自己做，发动机、车轮和核心由汽车厂供应，手工做的也收。五档换一种工艺：塑料板碳化成碳纤维，铺成筒段，进热压罐固化，出来的机身段和铆的通用。厂房只要求排风，每 8000 格一台排风扇。样板在 `tools/gen_campus_air.py`，小车间和大厂房各有一张图纸，跑道和停机坪上停着能开的飞机。数值都是暂定。

设备和中间料登记在 `crates/mw-content/src/aircraft_items.rs`：

- 飞机厂终端（`plant_terminal_air`）：围合厂房的终端，排风达标就开工。
- 蒙皮拉伸机（`air_stretcher_t4`）：把铝板拉成弧形蒙皮。
- 自动铆接机（`air_riveter_t4`）：蒙皮和铝杆铆成机身段。
- 机翼装配架（`air_wing_jig_t4`）：在型架上装出机翼。
- 尾翼装配台（`air_tail_jig_t4`）：装出尾舵。
- 桨叶铣床（`air_prop_mill_t4`）：整块铝料铣成螺旋桨。
- 航电装配台（`air_gyro_bench_t4`）：装陀螺仪。
- 机身喷漆间（`air_sprayer_t4`）：给机身段喷漆并烘干。
- 机身对接台（`air_joiner_t4`）：一段段机身对准合拢。
- 飞机总装机位（`air_final_t4`）：装上机翼、发动机、起落架和座舱。
- 试车台（`air_test_stand_t4`）：拴住机尾开足马力试一遍。
- 气囊缝制台（`air_gasbag_t4`）：把布成批缝成气囊并涂胶，比手工省布。
- 飞艇系留吊架（`air_mooring_t4`）：把吊舱、发动机和加热器吊到气囊下面，出整架飞艇。
- 碳化炉（`air_carbonizer_t5`）：把塑料板烧成碳纤维束。
- 自动铺丝机（`air_layup_t5`）：碳纤维束带着树脂绕成筒段。
- 热压罐（`air_autoclave_t5`）：加热加压，把筒段固化成机身段。
- 飞机蒙皮（`aero_skin`）、机身段（`fuselage_section`）、漆面机身段（`fuselage_painted`）、合拢机体（`airframe_joined`）、待试车飞机（`plane_untested`）、碳纤维束（`carbon_tow`）、未固化筒段（`composite_green`）：厂内流转的料。

## 31 面板厂

信息时代的电子厂，把玻璃厂的基板玻璃做成显示屏。玻璃先镀膜、曝光、刻蚀成阵列。五档做液晶屏：盖一张彩膜玻璃，灌液晶，切成六块，贴驱动芯片和背光板，点亮检测。六档从阵列之后分出去做自发光屏：蒸镀发光层，薄膜封装，切开贴芯片，少用一张玻璃，也不要液晶和背光。厂房要洁净度 70 和排风。刻蚀用过的药液没接出液口就直接排掉，接到大型焚烧炉可以当燃料。样板在 `tools/gen_campus_display.py`，小车间和大厂房各有一张图纸。数值都是暂定。

屏幕的去处：装配机里一块液晶屏加铝板出八格监控屏或四块信息屏，两块出一座控制台或指挥台；自发光屏做手持信息屏；汽车厂的数字仪表装配台用它装载具核心。不用屏幕的老配方照样能做。

设备和材料登记在 `crates/mw-content/src/display_items.rs`：

- 面板厂终端（`plant_terminal_display`）：围合厂房的终端，洁净度和排风达标就开工。
- 面板镀膜线（`dp_coater_t5`）：五节真空腔，给基板玻璃镀上铜膜。
- 面板光刻机（`dp_stepper_t5`）：石台托着玻璃从一排镜头下走过，逐条曝光。
- 湿法刻蚀线（`dp_etcher_t5`）：药液洗掉多余的膜，得到阵列玻璃。
- 成盒线（`dp_cell_line_t5`）：两张玻璃夹一层液晶，压合后切成液晶盒。
- 模组贴合机（`dp_bonder_t5`）：沿屏边压上驱动芯片，再垫背光板。
- 点亮检测台（`dp_tester_t5`）：轮流点亮纯色画面，相机逐块检查。
- 发光层蒸镀机（`dp_evaporator_t6`）：四只真空腔围着机械手，在阵列玻璃上蒸出发光层。
- 薄膜封装线（`dp_sealer_t6`）：热辊压上封装膜，激光切成薄屏片。
- 薄屏贴合机（`dp_bonder_t6`）：给薄屏片贴芯片，当场点亮校正。
- 数字仪表装配台（`car_dash_line_t5`）：放在汽车厂里，一块液晶屏装两套载具核心。
- 镀膜玻璃（`panel_filmed`）、曝光玻璃（`panel_exposed`）、阵列玻璃（`panel_array`）：两条线共用的前三道半成品。
- 液晶盒（`panel_cell`）、待检屏（`panel_module`）：液晶屏线的半成品。
- 发光玻璃（`panel_lit`）、薄屏片（`panel_thin`）：自发光屏线的半成品。
- 液晶显示屏（`display_panel`）、自发光显示屏（`display_panel_fine`）：成品。

## 32 数据中心

后工业时代的厂。贴片厂的主板、封装厂的芯片和钢板装成服务器，上架通电，液冷泵把热水送进冷却塔凉下来再用。在跑的机柜经汇聚交换机柜给库网供算力：每台 2 份算力，每 4 台多一路订单调度，缺电时整间减半。库网控制核贴着交换机柜放才算数。厂房要恒温和防静电。数值都是暂定。

设备和中间料登记在 `crates/mw-content/src/datacenter_items.rs`：

- 数据中心终端（`plant_terminal_data`）：围合机房的终端。
- 服务器装配台（`dc_bench_t6`）：主板、芯片、钢板装成服务器。
- 服务器机柜（`dc_rack_t6`）：吃服务器和冷却水，挨着泵组、控制柜和配电柜。
- 冷却塔（`dc_tower_t6`）：把热水凉回纯水，蒸发掉一成。
- 汇聚交换机柜（`dc_switch_t6`）：库网取算力的地方。
- 精密空调（`plant_hvac`）、防静电地板（`plant_esd_floor`）：厂房条件。
- 服务器（`server_node`）：装配台的产物，在架上用一段时间就报废。
- 光模块装配台（`dc_bench_optical`）：服务器插两只光模块，成为光互连服务器（`server_node_optical`）。
- 光互连机柜（`dc_rack_optical`）：吃光互连服务器，耗电是普通机柜三倍、冷却水两倍。用光纤接到交换机柜（两端相距不超过 4 格，可经已接上的光互连机柜接力，一台交换机柜最多带 8 台）的每台给 6 份算力、订单调度上顶两台；没接上的和普通机柜一样。
- 神经机架（`dc_rack_neural`）：吃排产神经处理器和营养液，排出废培养液。要接电（机架）、数据（`mw-bioprocess` 的环网接到交换机柜）、营养和废液四路。
- 预测机架（`dc_rack_predictive`）：普通服务器机柜换上预测维护处理器，同样的服务器和电跑两倍时间，另外要一路营养液。

神经机架的规则在 `crates/mw-bioprocess`：面挨面的机架是一个供养环，共用管路更省，环里有一台没在跑就整环停；分成几个环互不牵连。认方块和存档归 `mw-mod-bioprocess`。数值都是暂定。

## 33 火箭厂和发射场

信息时代的终点。厂里从板材做到整箭：焊贮箱，装发动机，每台都点着试一次车，箭体段躺着对接，卫星另做，最后在 36 米高的塔里立着摞成一枚。六档的火箭一次性用掉；七档换一条路，贮箱用金属粉整体打印，助推级飞完落回发射台，进厂翻修再装一枚，每趟只新做上面一级。小的探空火箭少两道工序，车间里就能做。厂房要洁净度 60 和排风，每 8000 格一台排风扇。

发射场是四件露天设备，互相按距离认：塔架离发射台 20 格内，转运坞和控制台 256 格内。火箭送进转运坞，推进剂罐送进发射台，转运车把火箭立着运上台，一罐一罐加满，倒数十秒升空。任务结束，返回舱带着星际微粒落回，货从转运坞取；坞里堆满就不再出下一枚。右键四件中的任何一件都能看到在等什么，也能改成加满后等人按发射。停电只停加注和倒计时，天上的照飞。拆掉发射台，台上的火箭和罐退回来，天上的归最近的另一座台。

| 火箭 | 推进剂 | 任务 | 带回 |
| --- | --- | --- | --- |
| 探空火箭 | 6 罐 | 2 分钟 | 星际微粒 8 |
| 运载火箭 | 32 罐 | 10 分钟 | 星际微粒 64 |
| 可回收火箭 | 40 罐 | 10 分钟 | 星际微粒 96，助推级 1 |

规则归 `mw-launch`，认方块和配套归 `mw-mod-launch`，货、电和窗口由 `mw-factory-host` 接上；单机和联机画的是同一份位置数据。样板在 `tools/gen_campus_rocket.py`，小车间和大厂房各有一张图纸。数值都是暂定。

设备和材料登记在 `crates/mw-content/src/rocket_items.rs`：

- 火箭厂终端（`plant_terminal_rocket`）：围合厂房的终端，洁净度和排风达标就开工。
- 贮箱焊接机（`rk_tank_welder_t6`）：筒段在滚轮架上转，焊头沿缝走。
- 发动机装配台（`rk_engine_bench_t6`）：两只机械臂给倒挂的喷管接管路。
- 发动机试车台（`rk_test_stand_t6`）：烧燃油和氧，每台点着一次才算合格。
- 箭体对接线（`rk_stage_line_t6`）：两只贮箱和一台发动机沿轨道合拢。
- 探空火箭装配架（`rk_sounding_bench_t6`）：一只贮箱一台发动机，直接装成小火箭。
- 卫星装配台（`rk_sat_bench_t6`）：装太阳翼、电池和收集器。
- 垂直总装塔（`rk_stack_tower_t6`）、快速总装塔（`rk_stack_tower_t7`）：立着摞箭体、装卫星、扣整流罩。
- 推进剂灌装架（`rk_propellant_rack_t6`）：氢和氧灌成罐。
- 整体贮箱打印机（`rk_tank_printer_t7`）：用铝粉和碳粉一圈圈打出贮箱。
- 助推级装配线（`rk_booster_line_t7`）、助推级翻修台（`rk_refurb_t7`）：做新的，和把飞回来的洗净换隔热层。
- 发射台（`launch_pad_t6`）、发射塔架（`launch_tower_t6`）、火箭转运坞（`crawler_dock_t6`）、发射控制台（`launch_desk_t6`）：发射场的四件。
- 箭体贮箱（`rocket_tank`）、整体贮箱（`rocket_tank_printed`）、待试发动机（`rocket_engine_raw`）、火箭发动机（`rocket_engine`）、箭体段（`rocket_stage`）、可回收助推级（`rocket_booster`）、采集卫星（`collector_satellite`）：厂内流转的料。
- 返回的助推级（`rocket_booster_used`）：从转运坞取出来，送回厂里翻修。
- 推进剂罐（`propellant_can`）、探空火箭（`rocket_sounding`）、运载火箭（`rocket_carrier`）、可回收火箭（`rocket_reusable`）：成品。

## 34 机器人厂

未来智能时代的整机厂，造出来的机器人归指挥台调度。铜线绕成伺服电机，钢齿轮装成减速器，两样配控制板装成关节模组；关节、感知头、电池和外壳总装成机器人，调试过才下线。七档换一种工艺：铜箔直接印成扁平线圈，做成不要减速器和控制板的直驱关节，出来的关节通用。出两种机器人：会飞的搬运机用 6 个关节，走履带、带两条臂的施工机用 16 个。感知头要封装厂的芯片，没建封装厂时用手装台拿六档控制板慢慢做；铜箔来自铜厂或压箔机。厂房要防静电，每 200 格内部空间铺一块防静电地板，不要求洁净。样板在 `tools/gen_campus_robot.py`，小车间和大厂房各有一张图纸，路南的指挥亭里有真的指挥台和工程仓。数值都是暂定。

机器人的用法：生存里照图整座搭建（多方块补齐、厂房图纸）要工程仓里放着至少一台施工机器人，没有时工程单位只能挖和填；下令后机器人留在仓里即可。放进工程仓，每台搬运机器人多一架飞行机，每台施工机器人多一辆工程车，加上白给的 4 架和 2 辆，最多 20 架和 8 辆。机器人一直留在仓里，不会被当料用掉；拿出来，那台做完手上的活就少掉。规则在 `crates/mw-crew`，单机和联机一样。

设备和材料登记在 `crates/mw-content/src/robot_items.rs`：

- 机器人厂终端（`plant_terminal_robot`）：围合厂房的终端，防静电达标就开工。
- 电机绕线机（`rb_winder_t6`）：三根轴同时往定子上绕铜线。
- 减速器装配台（`rb_reducer_bench_t6`）：压装齿圈和行星轮。
- 关节装配线（`rb_joint_line_t6`）：三条机械臂在皮带边上装电机、减速器和控制板。
- 感知头装配台（`rb_head_bench_t6`）、感知头手装台（`rb_head_hand_t6`）：装镜头和芯片，后一种用控制板代替芯片。
- 搬运机总装线（`rb_carrier_line_t6`）、施工机总装线（`rb_builder_line_t6`）：机械臂把关节、电池和外壳装成整机。
- 悬停调试笼（`rb_carrier_cage_t6`）：罩着网，让搬运机起飞、侧倾、落下。
- 行走调试道（`rb_builder_course_t6`）：施工机开过减速带，到头举一次重物。
- 线圈印刷机（`rb_coil_printer_t7`）、直驱关节台（`rb_direct_joint_t7`）：七档的两道工序。
- 伺服电机（`servo_motor`）、关节减速器（`joint_reducer`）、印刷线圈（`flat_coil`）、关节模组（`joint_module`）、感知头（`sensor_head`）、待调试搬运机（`carrier_untested`）、待调试施工机（`builder_untested`）：厂内流转的料。
- 搬运机器人（`robot_carrier`）、施工机器人（`robot_builder`）：成品。

## 35 洁净室部件

半导体厂和面板厂的洁净室用的墙、顶、地板和门，别的厂房也能用。墙板和灯板只是外壳；地板算防静电条件；黄光区一套给光刻间用，琥珀色的灯和窗只影响观感。风淋门按门算外壳，开着也不掉洁净度，普通洁净门开着会掉。压差指示灯每刻看所在厂房：洁净度到了开工要求亮绿灯，不够或漏气亮红灯，不挨着成形厂房时不亮。配方按批做，数值都是暂定。

芯片厂房、芯片车间、面板厂房和面板车间的一键图纸都带一块黄光区，封装的两张只换白墙、灯板和地板。半导体厂区样板在 `tools/gen_campus_silicon.py`：大晶圆厂房和封装厂房都能开工，沙从西边进，裸片经一根管送去封装，成品芯片从东边出；厂区脚本里的隔间和灯带写在 `tools/campus_clean.py`。

| id | 名称 | 档位 | 一句话作用 | 来源篇 |
| --- | --- | --- | --- | --- |
| base:cleanroom_wall | 洁净墙板 | — | 洁净室的白色墙板 | circuits |
| base:cleanroom_ceiling | 洁净灯板 | — | 嵌在洁净室顶上的灯，也是外壳 | circuits |
| base:yellowroom_wall | 黄光区墙板 | — | 光刻间的米黄墙板 | circuits |
| base:yellowroom_ceiling | 黄光灯板 | — | 光刻间的黄色灯，也是外壳 | circuits |
| base:yellowroom_floor | 黄光区防静电地板 | — | 光刻间的防静电地板 | circuits |
| base:yellowroom_window | 防紫外观察窗 | — | 琥珀色的窗，看得见光刻间里面 | circuits |
| base:plant_filter_yellow | 黄光区过滤单元 | — | 和二级厂房过滤单元一样，灯光换成黄色 | circuits |
| base:air_shower | 风淋门 | — | 洁净室的入口，开着也不掉洁净度 | circuits |
| base:plant_gauge | 压差指示灯 | — | 嵌在厂房墙上，洁净度达标亮绿灯，不达标或漏气亮红灯 | circuits |

## 36 光刻掩模

光刻机按掩模版曝光：每四片镀膜片耗一张版。掩模基板用玻璃和铬粉在装配机上做，再送进晶圆厂里的直写机写图形。直写很慢，一台直写机供得上几台光刻机。数值都是暂定。

| id | 名称 | 档位 | 一句话作用 | 来源篇 |
| --- | --- | --- | --- | --- |
| base:mask_writer_t5 | 掩模直写机 | t5 | 厂房内设备，把图形写到掩模基板上 | circuits |
| base:mask_blank | 掩模基板 | — | 镀了铬、等着写图形的玻璃板 | circuits |
| base:photomask | 掩模版 | — | 光刻机曝光用的图形底版，用几批就报废 | circuits |

## 37 生物制造和神经处理器

智能时代。菌种由通用培养基起步，不用养蜂和种地。分批发酵在化工控制器上做，换产品快；连续线在生物厂房里做，产量高但一套只出一种。缺蒸汽、压缩空气或营养液只停在当前这一步，补上接着做，料不会坏。厂房要洁净度 90 和排风。培养出的神经组织接上电极后按用途训练成排产、图像检测或预测维护处理器，改用途要重新训练。副产各有去处：废培养液进沼气，死细胞做肥料或饲料，层析废液回收盐。生物塑料和酶给化工省能耗，都是支线做法，不是任何主线材料的唯一来源。数值都是暂定。

设备和材料登记在 `crates/mw-content/src/bio_items.rs`，流体和流体配方在 `data/topics/bio.json`：

- 生物厂房终端（`plant_terminal_bio`）：围合厂房的终端。
- `bio_sterilizer`、`bio_seed_tank`、`bio_fermenter`、`bio_centrifuge`、`bio_chromatograph`：灭菌、接种、连续发酵、离心、层析。
- `bio_seeder`、`bio_perfusion`、`bio_inspector`、`bio_bonder`：支架接种、灌流培养、成熟检测、电极接合。
- 神经检测台（`pcb_tester_neural`）：电路板厂的检测工位换上图像检测处理器，更省电。
- 中间料：菌种（`industrial_strain`）、粗酶（`crude_enzyme`）、酶制剂（`enzyme_prep`）、生物塑料（`bioplastic_resin`）、凝胶支架（`gel_scaffold`）、接种支架、生组织和成熟组织、电极阵列（`electrode_array`）、神经组织（`neural_tissue`）、三种处理器（`processor_schedule` `processor_vision` `processor_predict`）。
## 37 纳米碳厂

智能时代的厂。进料是镍或铁催化剂（装配机用氧化铝和金属粉做）、轻气、乙烯、铜箔、盐酸和塑料板。催化剂决定长出来的是什么：镍床快，出短管，只能做导电填料；铁床慢，出长管阵列，能纺长丝；铜箔上长石墨烯。尾气里的氢和洗出来的废酸从流体出口出去，催化金属洗回成金属粉。厂房要排风。设备和料登记在 `crates/mw-content/src/nanocarbon_items.rs`，工序在 `crates/mw-factory-host/src/plants/nano.rs`。数值都是暂定。

用处：石墨烯片在装配机上做裂变散热片和电池电芯，导电填料做六档电缆，长丝做预浸料。

- 纳米碳厂终端（`plant_terminal_nano`）：围合厂房的终端，排风达标就开工。
- 短管流化沉积炉（`nano_cvd_short_t6`）：厂房内设备，镍催化剂上通轻气长短纳米管。
- 长管阵列沉积炉（`nano_cvd_long_t6`）：厂房内设备，铁催化剂上通乙烯长长管阵列，慢三倍。
- 石墨烯沉积炉（`nano_cvd_graphene_t6`）：厂房内设备，铜箔上通轻气长单层石墨烯。
- 短管酸洗槽（`nano_wash_short_t6`）：厂房内设备，盐酸洗掉催化剂，回收镍粉。
- 长管酸洗槽（`nano_wash_long_t6`）：厂房内设备，酸洗长管，回收铁粉。
- 铜箔蚀刻槽（`nano_etch_t6`）：厂房内设备，蚀掉铜箔取下石墨烯，回收铜粉。
- 导电填料分散机（`nano_disperser_t6`）：厂房内设备，短管分散进塑料做导电填料。
- 纳米管纺丝机（`nano_spinner_t6`）：厂房内设备，长管纺成长丝。

厂内流转的料：镍催化剂床（`nano_catalyst_ni`）、铁催化剂床（`nano_catalyst_fe`）、带渣短纳米管（`cnt_short_soot`）、带渣纳米管阵列（`cnt_forest`）、铜箔石墨烯（`graphene_foil`）、短纳米管（`nanotube_short`）、长纳米管（`nanotube_long`）、石墨烯片（`graphene_sheet`）、导电填料（`conductive_filler`）、纳米管长丝（`nanotube_filament`）。

## 38 复合材料厂

智能时代的厂，把碳纤维束做成承力件。铺层分两种：单向铺层省料省工，只能做梁；多向铺层做板。热压罐分梁炉、板炉和混装炉，混装不用攒料，每件费电更多。洁净度决定检测良率，缺陷件可以补层降级当板用。厂房要洁净。

布局规则：标“长件工位”的设备要排在同一条直线上（同一高度，并且同一排或同一列），长件不掉头。台数最多的那条线照常干活，不在线上的停着，终端报“长件工位没排成直线”。规则在 `crates/mw-mod-plant`。

用处：胶接台出载具机翼、螺旋桨和火箭贮箱，都比原做法省料；磨出的短纤做玻纤板。飞机厂和火箭厂原有的做法不变。设备和料登记在 `crates/mw-content/src/composite_items.rs`。数值都是暂定。

- 复合材料厂终端（`plant_terminal_composite`）：围合厂房的终端，洁净达标就开工。
- 预浸机（`comp_prepreg_t6`）：厂房内设备，碳纤维束浸环氧树脂成预浸料。
- 单向铺层机（`comp_layup_uni_t6`）：长件工位，沿一个方向铺层，只能做梁。
- 多向铺层机（`comp_layup_quasi_t6`）：厂房内设备，多方向铺层做板，费料费工。
- 真空袋台（`comp_vacuum_table`）：铺层机旁的真空袋台模块。
- 长件热压罐（`comp_autoclave_beam_t6`）：长件工位，整炉固化梁。
- 板件热压罐（`comp_autoclave_panel_t6`）：厂房内设备，整炉固化板。
- 混装热压罐（`comp_autoclave_mixed_t6`）：长件工位，梁板同炉，每件费电更多。
- 热压罐气源站（`comp_pressure_station`）：热压罐旁的加压站模块。
- 长梁脱模台（`comp_trim_beam_t6`）：长件工位，梁脱模修边，出边角料。
- 板件脱模台（`comp_trim_panel_t6`）：厂房内设备，板脱模修边，边角料更多。
- 长梁超声检测架（`comp_ndt_beam_t6`）：长件工位，超声检测梁，不洁净时开工废品多。
- 板件超声水槽（`comp_ndt_panel_t6`）：厂房内设备，超声检测板。
- 复合材料修补台（`comp_repair_t6`）：厂房内设备，缺陷件补层后降级当板用。
- 短纤粉碎机（`comp_chopper_t6`）：厂房内设备，边角料磨成短纤。
- 机翼胶接架（`comp_wing_bond_t6`）：厂房内设备，梁和板胶接成载具机翼。
- 桨叶胶接模（`comp_blade_bond_t6`）：厂房内设备，两根梁胶接成螺旋桨。
- 贮箱胶接工装（`comp_tank_bond_t6`）：厂房内设备，板、梁和铝板胶接成火箭贮箱。

厂内流转的料：碳纤维预浸料（`prepreg`）、装袋梁坯（`bagged_beam`）、装袋板坯（`bagged_panel`）、固化梁坯（`cured_beam`）、固化板坯（`cured_panel`）、待检梁（`trimmed_beam`）、待检板（`trimmed_panel`）、复合材料承力梁（`composite_beam`）、复合材料蒙皮板（`composite_panel`）、带缺陷层压件（`flawed_laminate`）、复合材料边角料（`composite_offcut`）、磨碎短纤（`chopped_fiber`）。
## 39 造纸厂

信息时代的厂（五档，#5315），终端 `plant_terminal_paper`。甘蔗手工造纸照旧保留。

- **制浆**：削片后分两路。磨石磨机械浆，得率高、耗电大、强度低；蒸煮锅用白液出化学浆，得率低、强度高，同时出等量黑液。
- **回收**：黑液蒸发后进回收炉，发蒸汽、出绿色熔渣；苛化变回白液（用掉 2000 回来 1900），白泥进回转窑烧回生石灰。不回收就一直买碱，黑液要靠处理炉。
- **漂白**：氯漂快、不掉料、废水多；氧漂慢一倍、掉一成料、只出普通废水。
- **打浆与配浆**：低打浆度出滤纸，高打浆度出绝缘纸料，机械浆和化学浆三比一配纸板料。
- **纸机**：网部、压榨、烘缸、圆网和纸板机都是长件，要排在一条水平直线上，错开的那台停机并报原因。快烘缸出书写纸，慢烘缸出绘图纸。
- **白水**：回收机收回九成水和短纤。
- **印刷**：纸加蓝染料出标签。原有的线圈和电路板印刷不变。
- **用处**：滤纸做一档厂房滤芯，绝缘纸代替聚乙烯片做三档、五档电缆，纸板加标签做箱子，绘图纸做过滤卡。原做法都保留。

数值都是暂定。还没做的：锯末当原料、废纸回浆、电机用绝缘纸。


## 39 增材车间

智能时代的车间。进料是海绵钛、高温合金锭、铝锭、氩气和氮气。金属先雾化成粉，筛成细粉和粗粉：细粉打内部流道，粗粉打得快。打印坯经热等静压闭合孔洞，再做断层扫描，扫描良率看开工时的洁净度，废件回炉。打印有工艺窗口：在终端里调参试产、固化工艺卡之后才满产，没调时首个产物出八分之七（向下取整）；整体叶轮一次只打一件，不设窗口。车间有整座厂房图纸（`additive_shop`）。设备和料登记在 `crates/mw-content/src/additive_items.rs`，工序在 `crates/mw-factory-host/src/plants/additive.rs`。数值都是暂定。

布局规则：筛分机、回收筛和掺混机是粉尘工位，雾化塔和热等静压炉是热源。粉尘工位主格离任何热源主格的水平距离（两个方向取大的）不到 10 格就停机，终端报“粉料工位离炉子或精加工太近”。规则在 `crates/mw-mod-plant`。

用处：扫描台出的叶片就是涂层燃机叶片；喷注器让火箭发动机省一半钛板和铜板；换热芯做裂变堆热均衡块；一体关节壳让关节模组不再要减速器；补件打印机直接出钛齿轮。原来的做法都不变。

整体叶轮与维修：整体高温合金叶轮和装配的高温合金叶轮在大型汽轮机里性能一样，省掉叶片和逐级轮芯。这两种叶轮磨到寿命、换上备件时，旧件退回控制器出料格；出料格满着就先不换。装配叶轮换两片叶片修好，整体叶轮只能拆了回炉成 4 块高温合金锭。喷注器、换热芯和关节壳做进别的部件后不磨损，没有维修规则。

- 增材车间终端（`plant_terminal_additive`）：围合厂房的终端，洁净达标就开工。
- 钛气雾化塔（`am_atomizer_ti`）：厂房内热源设备，海绵钛在氩气里雾化成粉。
- 镍合金气雾化塔（`am_atomizer_ni`）：厂房内热源设备，高温合金锭用氩氮混合气雾化。
- 铝气雾化塔（`am_atomizer_al`）：厂房内热源设备，铝锭在氮气里雾化。
- 钛粉筛分机（`am_sieve_ti`）：粉尘工位，钛粉分细粗，超差的回炉。
- 镍粉筛分机（`am_sieve_ni`）：粉尘工位，镍合金粉分细粗。
- 铝粉筛分机（`am_sieve_al`）：粉尘工位，铝粉分细粗。
- 镍旧粉回收筛（`am_recover_ni`）：粉尘工位，镍旧粉回筛成细粉，有损耗。
- 钛旧粉回收筛（`am_recover_ti`）：粉尘工位，钛旧粉回筛成细粗两份。
- 新旧粉掺混机（`am_blender_ni`）：粉尘工位，旧粉掺粗粉接着用。
- 叶片打印机（`am_print_blade`）：厂房内设备，细粉打带冷却流道的叶片坯。
- 掺旧粉叶片打印机（`am_print_blade_aged`）：厂房内设备，掺旧粉打叶片坯，出坯少一件。
- 喷注器打印机（`am_print_injector`）：厂房内设备，打整体喷注器坯。
- 换热器细粉打印机（`am_print_exchanger`）：厂房内设备，细粉打换热芯，慢而省粉。
- 换热器粗粉打印机（`am_print_exchanger_fast`）：厂房内设备，粗粉打换热芯，快而费粉。
- 关节壳细粉打印机（`am_print_shell`）：厂房内设备，细粉打关节壳。
- 关节壳粗粉打印机（`am_print_shell_fast`）：厂房内设备，粗粉打关节壳。
- 补件打印机（`am_print_gear`）：厂房内设备，粗粉直接打钛齿轮补件。
- 叶片热等静压炉（`am_hip_blade`）：厂房内热源设备，叶片坯热等静压。
- 喷注器热等静压炉（`am_hip_injector`）：厂房内热源设备，喷注器坯热等静压。
- 换热器热等静压炉（`am_hip_exchanger`）：厂房内热源设备，换热器坯热等静压。
- 关节壳热等静压炉（`am_hip_shell`）：厂房内热源设备，关节壳坯热等静压。
- 叶片断层扫描台（`am_scan_blade`）：厂房内设备，断层扫描出燃机叶片。
- 喷注器断层扫描台（`am_scan_injector`）：厂房内设备，断层扫描出喷注器。
- 换热器断层扫描台（`am_scan_exchanger`）：厂房内设备，断层扫描出换热芯。
- 关节壳断层扫描台（`am_scan_shell`）：厂房内设备，断层扫描出关节壳。
- 惰性气体手套箱（`am_inert_station`）：筛分机和掺混机旁的手套箱模块。
- 整体叶轮打印机（`am_print_blisk`）：厂房内设备，细粉打整只叶轮坯。
- 叶轮热等静压炉（`am_hip_blisk`）：厂房内热源设备，叶轮坯热等静压。
- 叶轮断层扫描台（`am_scan_blisk`）：厂房内设备，断层扫描出整体叶轮。

厂内流转的料：钛雾化粉（`am_raw_ti`）、镍合金雾化粉（`am_raw_ni`）、铝雾化粉（`am_raw_al`）、钛细粉（`am_fine_ti`）、镍合金细粉（`am_fine_ni`）、铝细粉（`am_fine_al`）、钛粗粉（`am_coarse_ti`）、镍合金粗粉（`am_coarse_ni`）、铝粗粉（`am_coarse_al`）、用过的钛粉（`am_used_ti`）、用过的镍合金粉（`am_used_ni`）、掺旧镍合金粉（`am_aged_ni`）、叶片打印坯（`am_green_blade`）、喷注器打印坯（`am_green_injector`）、换热器打印坯（`am_green_exchanger`）、关节壳打印坯（`am_green_shell`）、致密叶片坯（`am_dense_blade`）、致密喷注器坯（`am_dense_injector`）、致密换热器坯（`am_dense_exchanger`）、致密关节壳坯（`am_dense_shell`）、打印喷注器（`am_injector`）、微通道换热芯（`am_exchanger`）、一体化关节壳（`am_joint_shell`）、叶轮打印坯（`am_green_blisk`）、致密叶轮坯（`am_dense_blisk`）、整体高温合金叶轮（`turbine_rotor_blisk`）、磨损的高温合金叶轮（`turbine_rotor_superalloy_worn`）、磨损的整体叶轮（`turbine_rotor_blisk_worn`）。
厂内流转的料：钛雾化粉（`am_raw_ti`）、镍合金雾化粉（`am_raw_ni`）、铝雾化粉（`am_raw_al`）、钛细粉（`am_fine_ti`）、镍合金细粉（`am_fine_ni`）、铝细粉（`am_fine_al`）、钛粗粉（`am_coarse_ti`）、镍合金粗粉（`am_coarse_ni`）、铝粗粉（`am_coarse_al`）、用过的钛粉（`am_used_ti`）、用过的镍合金粉（`am_used_ni`）、掺旧镍合金粉（`am_aged_ni`）、叶片打印坯（`am_green_blade`）、喷注器打印坯（`am_green_injector`）、换热器打印坯（`am_green_exchanger`）、关节壳打印坯（`am_green_shell`）、致密叶片坯（`am_dense_blade`）、致密喷注器坯（`am_dense_injector`）、致密换热器坯（`am_dense_exchanger`）、致密关节壳坯（`am_dense_shell`）、打印喷注器（`am_injector`）、微通道换热芯（`am_exchanger`）、一体化关节壳（`am_joint_shell`）。
## 40 陶瓷车间

信息时代的车间，做氮化硅轴承、碳化硅密封环和氧化锆刀片。粉体合成之后球磨造粒，球坯冷等静压、环坯干压、刀片坯流延，各自排胶和烧结，再用金刚石磨到尺寸；磨削按开工时的洁净度判废。设备和料登记在 `crates/mw-content/src/ceramic_items.rs`，工序在 `crates/mw-factory-host/src/plants/ceramic.rs`。数值都是暂定。

布局规则：球磨机和破碎机是粉尘工位，离任何窑炉或磨床主格的水平距离不到 10 格就停机。排胶炉和烧结炉是长件工位，主格要排在一条直线上。

取舍：快速排胶换时间、损两成半；热压不出废件但产量低、费电；小余量磨削省磨料、少出一套。干压崩下的边和流延冲片剩下的边角是生坯废料，回磨后接着用。排胶废气可以当废气烧环炉的燃料（用电是常压炉的三分之一），用不完的接出料口送火炬。细粉粒度没有单独做成参数。

用处：装配机里陶瓷轴承让伺服电机多出两台，密封环让循环泵组省大半钢件，刀片让钛齿轮省四分之一钛板。原来的做法都不变。窑具、装甲和喷嘴没有做。

- 硅粉氮化炉（`cer_nitrider`）：热源设备，硅粉在氮气里烧成氮化硅。
- 碳化硅电炉（`cer_carbide_furnace`）：热源设备，石英粉和焦炭炼碳化硅。
- 氧化锆提纯釜（`cer_zirconia_reactor`）：锆砂浸出加镁稳定。
- 氮化硅球磨造粒机（`cer_mill_sin`）：粉尘工位。
- 碳化硅球磨造粒机（`cer_mill_sic`）：粉尘工位。
- 氧化锆球磨制浆机（`cer_mill_zr`）：粉尘工位，加水出浆。
- 冷等静压机（`cer_press_iso`）：慢而均匀，压轴承球坯。
- 干压机（`cer_press_dry`）：快，只压环坯。
- 流延机（`cer_caster`）：流延刀片坯。
- 轴承球排胶炉（`cer_debind_ball`）：长件热源工位。
- 快速排胶炉（`cer_debind_ball_fast`）：时间不到一半，八个坯出六个。
- 密封环排胶炉（`cer_debind_ring`）：长件热源工位。
- 刀片排胶炉（`cer_debind_sheet`）：长件热源工位。
- 气氛烧结炉（`cer_sinter_gas`）：氮气气氛，八坯出七个。
- 热压烧结炉（`cer_sinter_hot`）：热压，一炉两个，无废件，耗电大。
- 常压烧结炉（`cer_sinter_ring`）：常压烧结碳化硅环。
- 刀片烧结炉（`cer_sinter_sheet`）：常压烧结氧化锆片。
- 金刚石合成压机（`cer_diamond_press`）：石墨在铁熔剂里合成磨料。
- 轴承球研磨机（`cer_grind_ball`）：精加工，八坯两份磨料出四套轴承。
- 小余量研磨机（`cer_grind_ball_lean`）：精加工，省一份磨料和时间，只出三套。
- 密封环端面磨床（`cer_grind_ring`）：精加工。
- 刀片磨床（`cer_grind_insert`）：精加工。
- 崩边料回磨机（`cer_remill_sic`）：粉尘工位，环坯崩边料回磨成碳化硅造粒料。
- 边角料回浆机（`cer_remill_zr`）：粉尘工位，流延边角料加水回浆。
- 废气烧环炉（`cer_sinter_ring_gas`）：长件热源工位，烧排胶废气，省电。
- 废件破碎机（`cer_crusher`）：粉尘工位，废件破碎成碳化硅粗料。
- 粉体除尘罩（`cer_dust_hood`）：球磨机和破碎机旁的除尘模块。

厂内流转的料：氮化硅粉（`cer_sin_powder`）、碳化硅粉（`cer_sic_powder`）、稳定氧化锆粉（`cer_zr_powder`）、氮化硅造粒料（`cer_sin_granule`）、碳化硅造粒料（`cer_sic_granule`）、氧化锆流延浆（`cer_zr_slurry`）、轴承球生坯（`cer_ball_green`）、密封环生坯（`cer_ring_green`）、刀片流延生坯（`cer_sheet_green`）、排胶球坯（`cer_ball_brown`）、排胶环坯（`cer_ring_brown`）、排胶片坯（`cer_sheet_brown`）、烧结球毛坯（`cer_ball_blank`）、烧结环毛坯（`cer_ring_blank`）、烧结片毛坯（`cer_sheet_blank`）、陶瓷轴承（`cer_bearing`）、碳化硅密封环（`cer_seal_ring`）、陶瓷切削刀片（`cer_insert`）、金刚石磨料（`diamond_grit`）、环坯崩边料（`cer_ring_chip`）、流延边角料（`cer_sheet_offcut`）、陶瓷废件（`cer_scrap`）。

## 41 电网器材厂

电气时代的车间，做高压绝缘子。黏土和沙磨成瓷泥，制坯、干燥、上灰釉、烧成，过耐压试验；16 件里固定有 1 件不合格，碎瓷磨回瓷泥。设备和料登记在 `crates/mw-content/src/gridworks_items.rs`，工序在 `crates/mw-factory-host/src/plants/gridworks.rs`，图纸是 `gridworks_hall`。数值都是暂定。

绝缘子不再能在装配机里一步做出，轻量版保留原做法。户外绝缘子串和瓷套管在装配机里装。

厂里另一条线做油浸变压器芯体：润滑基础油过白土精制成变压器油；油箱焊接、铁芯套绕组、真空干燥、装瓷套管并真空注油、试验。注油冲洗下来的脏油接滤油机收回八成，没接就去火炬。完整版的四、五档变压器机器壳改用试验合格的芯体（四档 1 个、五档 2 个），轻量版保留原做法。

## 传动总装厂

电气时代的总装厂房：钢锭经连续加热、模锻、调质、齿轮加工、减速箱装配到驱动件总装，另有一条八件一批的跑合试验线。料和单机工序是同一批物品，单机做法保留。设备登记在 `crates/mw-content/src/driveline_items.rs`，工序在 `crates/mw-factory-host/src/plants/driveline.rs`，图纸是 `driveline_hall`。数值都是暂定。

布局取舍：
- 模锻压力线震地，齿轮加工中心和跑合试验线离它不到十格就停机。压力线旁省下的传送距离要拿停机换，所以厂房要分出热加工区和精密区。
- 减速箱装配岛和总装线是长件工位，要排成一条直线。
- 齿轮加工一批 64 秒，是最慢的一步（锻压 8 秒出 16 件），产线按节拍给它加机台。
- 模锻、加热、调质和精密工位都算热源，敞开处理粉的工位进这座厂也要离它们远。

5 到 10 人可以按热加工、齿轮、箱体、总装和跑合分工备料。
第二座厂是开关与铁塔车间（`switchyard_items.rs`、`plants/switchyard.rs`，图纸 `switchyard_hall`）。角钢轧制、冲孔、硫酸酸洗、热镀锌；断路器、互感器、电磁继电器三条支路加母线合装开关柜，合闸试验 8 台固定有 1 台接错线，装配机返工。直线、转角、终端三种塔件在装配机里拼。变电站合同的开关柜和母线两批货各多一种交法。

线路在厂外的地上立（`mw-gridline` 规则，`mw-mod-gridline` 接线）。出线间隔、开关柜、主变排成直线背对线路，这三格两侧空出检修通道；正前方 4 格内立终端塔，沿坐标轴走直线塔，只能在转角塔上拐直角，一层塔档距 16、两层 32，末端终端塔前面是对面的间隔。走通后按每格半秒放线试送电，两端间隔就成了一对远程输电站（容量和维持耗电照远程输电站算），电缆接在间隔顶上。塔坏了配对立刻解开。两条不共用塔、两端各相距 16 格内的线是双回。准星对着间隔显示投运进度、单回双回或断在哪。

## 束流大厅

粒子束给几样现有用途各开一条更好的路。设备登记在 `crates/mw-content/src/beam_items.rs`，规则在 `mw-beam`（束流怎么算）和 `mw-mod-beam`（沿方块追线），四种终端的工序在 `crates/mw-factory-host/src/plants/beam.rs`。数值都是暂定。

- 束线从质子源或电子枪开始直着走，只有弯转磁铁能拐弯。加速腔两格内要有泵组和配电柜，磁铁两格内要有配电柜，否则只当空管道。
- 聚焦磁铁管 4 段，之后每段丢 8%；两块紧挨着丢 5%。
- 岔口上直走能绕回岔口就是储存环（至少四块弯转磁铁），能量上限是最弱磁铁乘最短直边。其余出口各通一个终端，平分强度，低于 30% 开不了工。
- 离子注入（质子 10–60 兆电子伏）：清洗片 8 进 8 出。同步光曝光（环里电子 100 以上）：六档做第四代图形。同位素靶站（质子 80–200）：失效芯块重新活化。中子照相（质子 300 以上）：叶片涂层不出废件。
- 右键离子源能看每个终端收没收到束和原因。
- 还没做：靶件活化和衰减池，预制图纸。

## 40 焊接厂

电气时代的厂。备坡口、做焊条焊丝焊剂和保护气、预热、施焊、焊后热处理、探伤、刨开补焊。走哪条路决定焊缝放行到哪一级：冷焊只能抽检当普通构件；厚板预热、热处理、超声全检出一级承压焊缝件；薄板用气保焊和着色探伤；管道用氩弧焊和射线探伤。抽检快，全检慢且会退回次品。次品数是固定比例，不掷骰子。焊缝没热处理时超声台不收。

布局规则：铣边机、埋弧焊机和超声扫查轨是长件工位，要排成一条直线；射线探伤室和别的工位之间至少空 4 格，否则停着并报原因。规则在 `crates/mw-mod-plant`。

用处：高压锅炉、减温减压阀组、蒸汽烘房和火箭贮箱各多一条省料做法，原做法保留。设备和料登记在 `crates/mw-content/src/welding_items.rs`。数值都是暂定。

- 焊接厂终端（`plant_terminal_welding`）：围合厂房的终端。
- 坡口铣边机（`weld_bevel_mill_t4`）：长件工位，给厚板铣坡口。
- 下料剪板机（`weld_shear_t4`）：剪薄板料。
- 管口坡口机（`weld_pipe_beveler_t4`）：给不锈钢板和管车对口坡口。
- 焊条压涂机（`weld_coater_t4`）：钢条外压药皮。
- 焊条烘干箱（`weld_oven_t4`）：烘干焊条。
- 焊丝拉拔机（`weld_wire_drawer_t4`）：拉焊丝。
- 焊剂配料机（`weld_flux_mixer_t4`）：炉渣配石灰石和砂做焊剂。
- 二氧化碳发生器（`weld_co2_t4`）：烧焦炭出二氧化碳。
- 焊条头回收炉（`weld_stub_t4`）：焊条头回炉。
- 预热炉（`weld_preheat_t4`）：厚板焊前预热。
- 手工电弧焊台（`weld_arc_t4`）：手工电弧焊预热过的厚板。
- 冷焊工位（`weld_arc_cold_t4`）：不预热直接焊。
- 埋弧焊机（`weld_saw_t4`）：长件工位，埋弧焊长直缝。
- 气保焊台（`weld_mig_t4`）：气保焊薄板。
- 氩弧管焊机（`weld_tig_t4`）：氩弧焊管道。
- 焊后热处理炉（`weld_anneal_t4`）：焊后热处理。
- 焊缝抽检台（`weld_sample_t4`）：冷焊件抽检放行。
- 着色探伤台（`weld_dye_t4`）：着色查薄板表面。
- 超声扫查轨（`weld_ut_t4`）：长件工位，超声查厚焊缝。
- 射线探伤室（`weld_rt_t4`）：射线查环焊缝，要隔开。
- 胶片探伤室（`weld_film_t4`）：耗射线胶片和定影液，误判少，8 段放行 7 段；废定影液送去回收银。
- 厚焊缝刨补台（`weld_repair_thick_t4`）：厚焊缝刨开补焊。
- 薄板补焊台（`weld_repair_thin_t4`）：薄焊缝打磨补焊。
- 管口返修机（`weld_repair_pipe_t4`）：管口返修。

厂内流转的料：湿药皮焊条（`electrode_wet`）、药皮焊条（`stick_electrode`）、焊条头（`electrode_stub`）、焊丝（`welding_wire`）、埋弧焊剂（`saw_flux`）、薄板坡口件（`prep_plate`）、厚板坡口件（`prep_thick`）、管口坡口件（`prep_pipe`）、预热坡口件（`prep_hot`）、待检薄板焊缝（`weld_plate`）、冷焊焊缝（`weld_rough`）、待热处理厚焊缝（`weld_thick_hot`）、待检厚焊缝（`weld_thick`）、待检环焊缝（`weld_pipe`）、带缺陷薄焊缝（`flawed_plate_weld`）、带缺陷厚焊缝（`flawed_thick_weld`）、带缺陷环焊缝（`flawed_pipe_weld`）、普通焊接构件（`welded_member`）、合格薄板焊件（`sound_plate`）、一级承压焊缝件（`pressure_weld`）、合格环焊管段（`sound_pipe`）。
