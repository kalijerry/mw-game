# 高级光影效果表

对应 #7766。效果使用项目材质、天空、天气和景观输入，由 TypeScript 组织图，Slang 实现采样。启动、热更新、导出对照图和调试命令见[开发走查](advanced.md)。

## 画质与开关

[quality.ts](pack/advanced/quality.ts) 定义六档开发预算。距离单位为世界格，步数与样本数为上限。画质编号只在这个开发包内使用。默认 3，固定画面对照建议用 4。

| 档 | 每像素日月阴影样本 | 反射半径 | 漫反射查询半径 | 云步数 | 近雾步数 | 滤波半径 | 历史长度 | 泛光增益 |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 0 | 0 | 0 | 0 | 0 | 0 | 0 | 4 | 0 |
| 1 | 0 | 0 | 0 | 4 | 0 | 1 | 6 | 0.05 |
| 2 | 1 | 32 | 0 | 6 | 9 | 1 | 8 | 0.08 |
| 3 | 1 | 64 | 8 | 10 | 15 | 1 | 12 | 0.10 |
| 4 | 2 | 96 | 16 | 16 | 24 | 2 | 16 | 0.12 |
| 5 | 4 | 160 | 28 | 24 | 36 | 2 | 24 | 0.14 |

- 0 和 1 使用光栅变体。2 开始有日月软阴影、镜面查询和水底焦散。3 起增加一跳漫反射、细致云层、悬浮微粒及镜头。4 起水面近景做小步数体积云反射。5 在近处用双样本漫反射。
- `-NoRayQuery` 让任意档使用无加速结构的着色器。阴影贴图、接触遮蔽、近处屏幕空间交点、环境光、天空倒影和气象效果保留各自的档位。画外物体无法从本眼的屏幕空间找回。
- [look.ts](pack/advanced/look.ts) 中的 48 个参数为美术值，范围 0 到 2。运行中用 `--tune --look 名称=数值` 覆盖。0 通常关闭该贡献，速度为 0 时冻结相应变化。具体阈值、距离、采样仍由档位约束。

## 按画面查找

| 场景 | 重点与调整 | 实现 |
| --- | --- | --- |
| `canopy`、`morning-woods` | 低太阳高度时加强前向散射。沿视线累积消光，比较主光深度图及侧向遮挡，强调树冠缝隙，保留树荫里的暗部。`shafts`、`fogDensity`、`particles`、`wind` | [体积散射](pack/advanced/Volume.slang)、[悬浮微粒](pack/advanced/Precipitation.slang) |
| `misty-river`、`skyline` | 分层雾随高度、潮湿、尘埃、云量和室内开敞度变化。半分辨率近雾以同眼深度引导上采样，接远景大气与视距雾。`caveFog`、`lampHaze` | [远近雾](pack/advanced/Aerial.slangh)、[大气](pack/advanced/Atmosphere.slangh) |
| `day-cycle`、`red-headland` | 清晨、正午、黄昏、夜色共用昼夜时钟。积云按高度区间积分，叠加高空薄云、自遮挡、银边和地表云影。`sun`、`cloudAmount`、`cloudSpeed`、`cloudShadow`、`silver` | [天气底图](pack/advanced/weather.ts)、[三维云](pack/advanced/Clouds.slangh) |
| `moon-cove`、`northern-lights` | 天球转动、星点闪烁、星带、月相、低月光下的两层竖向极光。光带、散射辉光和高处弱光丝分别计算，细丝不会压暗主光带。月相影响天光、夜间投影及水面。`moon`、`stars`、`nebula`、`aurora`、`nightShafts` | [日月星空](pack/advanced/SkyLight.slangh) |
| `midday`、`lantern-pond` | 多尺度波面法线、岸线泡沫、天空和岸边倒影、折射路径上的河床亮纹。`waveSlope`、`waveSpeed`、`caustics`、`foam` | [表面](pack/advanced/Surface.slangh)、[水体](pack/advanced/Water.slangh) |
| `underwater` | 水下仰视采用不同折射率。临界角外全反射，窗口内透出岸上和天空。按水中光路做分色吸收、浑浊散射和折射光束。`waterFog`、`underwater`，后者只控制单目镜头扰动 | [反射折射](pack/advanced/Optics.slangh)、[水体](pack/advanced/Water.slangh) |
| `rain-woods`、`thunder`、`wind-pond` | 同一批世界空间雨滴逐眼投影，按风向遮挡表和本眼深度截断。亮度由天光、主光遮挡与邻近的灯贡献，雨滴粒径与降水量独立。近处雨滴触地溅落，水面与水洼按同一格网和触地时刻扩散水环。远处简化雨圈。`rain`、`ripples` | [雨线和遮挡](pack/advanced/Precipitation.slang)、[雨滴轨迹](pack/advanced/Drops.slangh) |
| `wet-path`、`pool-rain`、`after-rain` | 湿透的平坦表面按暴露度、吸水性和局部起伏积水。雨停后按环境湿度退水，反太阳方向可见主虹与副虹。`puddles`、`rainbow` | [湿润与积水](pack/advanced/Weather.slangh)、[大气](pack/advanced/Atmosphere.slangh) |
| `golden-village`、`lamp-room` | 用纹理导数对齐法线切线基，保留镂空轮廓，解码粗糙度、金属、吸水性、发光和凹陷。玻璃按平行薄板透光。`normal`、`relief`、`parallax`、`anisotropy` | [材质](pack/advanced/Geometry.slang)、[纹理过滤与近景视差](pack/advanced/Relief.slangh) |
| `lamp-room`、`night-lamp` | 日月软阴影、植被透光、局部灯和手上光源、接触遮蔽、镜面反射、一跳彩色间接光。`ambient`、`contact`、`emission`、`handLight`、`flicker`、`bounce`、`reflection` | [主光照](pack/advanced/Lighting.slang)、[硬件查询](pack/advanced/Query.slangh)、[间接光](pack/advanced/Indirect.slangh) |
| `sunlit-trees`、`near-lantern` | 亮点分两级扩散。曝光、色调映射、锐化和饱和度与照明解耦。单目可开眩光、光斑、暗角、景深、快门模糊、色散和颗粒。`bloom`、`glare`、`vignette`、`saturation`、`sharpen`、`contrast`、`aperture`、`focus`、`shutter`、`aberration`、`grain` | [泛光](pack/advanced/Bloom.slang)、[镜头](pack/advanced/Lens.slangh)、[摄影](pack/advanced/Camera.slangh)、[输出](pack/advanced/Present.slang) |

`focus=0` 取中心深度，非零时乘十得到对焦距离。`parallax` 以亮度和凹陷估计高度，默认关闭。材质只读项目已有通道。局部积水是着色效果，不改变水位或世界状态。透明层以独立反向深度维持出入水时的近处界面。保留最近一层与背后的实体，无法精确解出多层玻璃叠加。叶面摆动影响可见面、遮雨和主光阴影贴图，硬件查询使用驻留网格。

## 检查视图

`-ViewMode` 或 `--tune --debug` 选择下表编号。0 恢复合成画面。检查材质和像素判断时建议原生尺寸、不启用外部重建。颜色表示中间值，可用 [Present.slang](pack/advanced/Present.slang) 与 [Lighting.slang](pack/advanced/Lighting.slang) 对照。

| 编号 | 内容 | 观察方法 |
| --- | --- | --- |
| 1 | 16×16 可见块 | 带孔遮罩的无效像素保持黑色。实际跳过派发另看计数。 |
| 2、3 | 法线、线性基础色 | 转动视角检查凹凸方向，分辨贴图与光照变化。 |
| 4 | 当前像素到上帧的运动 | 静止时中灰，红绿通道为屏幕横纵方向。 |
| 5 | 主光可见率 | 地表白色为可见，黑色为遮挡。天空像素显示云层透射。 |
| 6 | 镜面命中距离 | 每 25 格映为一单位亮度。未命中为零。 |
| 7 | 历史拒绝与长度 | 红色为低置信，绿色为累积帧数除以 24。 |
| 8、9 | 原始采样、亮度检查 | 8 在滤波前重组直接、漫反射和镜面。9 用红色标出接近高光的区域。 |
| 10、11 | 材质分区、查询量 | 10 以材质标识着色。11 的红、绿、蓝分别表示日月、局部灯和漫反射、反射和透射。精确数量看 `counts`。 |
| 12、13 | 对数深度、空气散射 | 13 放大散射结果，观察树隙、檐口和雾层，不含地表颜色。 |
| 14 | 积水分布 | 红为地表水膜，绿为明水，蓝为湿度。 |
| 15、16 | 镜面、间接漫反射 | 原始贡献，16 放大两倍。使用光栅图时没有硬件漫反射查询。 |
| 17、18 | 水面透射、光程 | 18 的红为对数光程、绿为反射权重、蓝为长路径。水下临界角外绿通道应接近 1。 |
| 19 | 表面性质 | 红为粗糙度，绿为金属度，蓝为发光值，水面以透射颜色代替发光材质。 |
| 20、21 | 近级泛光、云层不透明度 | 在 `night-lamp` 和 `red-headland` 分别检查。 |
| 22 | 降雨深度 | 用 `rain-woods -Stereo`，红色小于 3 格，绿色为 3 到 7 格，蓝色更远，白色为溅落。两眼近处视差应大于远处。 |

## 图和历史的约定

1. [宿主相机](../desktop/src/render_host/native/camera.rs) 每帧提供两组眼空间基与非对称视锥，世界锚点与相机平移分开。[帧布局](pack/advanced/Frame.slangh) 的 0 至 23 行取本帧，24 至 47 行为上一已提交帧，48 至 53 行为时间历史、分辨率、输出与天气，54 至 65 行为临时美术值。每行四个浮点数。
2. [图入口](pack/advanced/pipeline.ts) 复用一份几何和可见块。分块列表含眼号和部分遮罩位图。光照、近雾、滤波、重建和泛光按间接参数执行。半分辨率雾优先使用对应 2×2 格内有效的本眼样本。未开启的重计算阶段以零工作组或专用图省去。
3. [场景](src/rays.cpp) 把静态几何按批保留，实例变化独立处理。硬件命中按同代对象、图元、重心插值查材质。日月阴影、近灯遮挡、漫反射和镜面各有距离与样本预算。静止且已收敛的部分漫反射像素、缓慢变化的云层交错刷新。失效、移出遮罩或显露边缘时重新采样。
4. [滤波](pack/advanced/Filter.slang) 用运动、深度、法线、材质和反射距离限制历史，维护亮度矩。按方差、深度和法线保边，先处理光照再乘表面颜色。内置 TAA 在亮度色度空间裁剪历史，水面与雨线降低复用。外部超分只取合成颜色、深度、运动和响应图。双目共用曝光，所有历史和邻域读取分眼。
5. [宿主](src/advanced.cpp) 遇到换图、世界改变、跳帧、穿过水面、转向或投影突变、原点变化、时间跳变和明显光照变化时重置历史。抖动按真实帧演进，生成帧不进入历史。曝光与色调映射后才绘制手持物和界面。
6. [重建节点](pack/advanced/reconstruct.ts) 在原图执行逐眼超分。仅单目窗口的最终插帧节点跨队列交接无界面颜色、含界面颜色、深度和运动。两条单写入方的共享时间线按帧槽交接。不做 CPU 图像回读。截图单独读回。
7. SDR 输出使用显示编码。原生 HDR 表面采用线性扩展色域，普通白按 200 尼特、肩部按 1000 尼特设计。经过插帧呈现时 [Hdr.slang](reconstruction/Hdr.slang) 把两份场景颜色一次转换到 HDR10 输出。离屏预览不能证明显示设备的实际亮度。
