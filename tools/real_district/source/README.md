# 街区来源快照

从仓库根目录运行。适配器读取 EPSG:6697 的纬度、经度和正高，用 JGD2011 的 GRS80 椭球在选区原点建立局部米制切平面。X 向东，Z 向南，高程沿用原始基准。默认窗口为 500 米见方，外加 32 米缓冲。对象按源标识去重，保留与窗口相交的完整对象，生成端负责格化裁切。中心、四角及跨片样例的复验夹具在本目录。

```sh
python3 -B -m tools.real_district.source verify /path/to/archive.zip --output /new/path/district.json
python3 -B -m tools.real_district.source stage /path/to/cache
python3 -B -m tools.real_district.source approve /path/to/cache
python3 -B -m unittest discover -s tools/real_district/source/tests
```

`verify` 可用 `--origin`、`--half-width` 和 `--layers dem bldg tran frn veg` 指定区域和图层。它报告选用成员数、规范化对象数、缓冲对象范围、区内地形顶点高程和缺失字段。`load(path)` 返回同一对象表，包括地形三角形、建筑轮廓、交通面、设施和植被。各点和平面环按本地米制坐标输出。道路级别的部分平面几何将源高程记为 0，地面采样以地形为准。部分图层覆盖边缘有缓冲对象，范围会越出输出窗口。

## 离线和回退

冻结发布记录保留下载位置、摘要和署名。 `stage` 按固定长度及 SHA-256 校验下载或本地导入，流式读取所选成员并验证关键图层。中途断开后再次执行会尝试续传。断网时已有快照按摘要校验后直接复用。也可传入 `--local /path/to/original.zip`。更新或回退时用 `--release /path/to/release.json` 选择已记录的发布，人工核查验证报告后再执行 `approve`。它原子更新 `active.json` 指针。备份时独立保存发布记录和对应的 ZIP，恢复时从备份导入新缓存目录，核对摘要及对象表后切换指针。如果系统强制终止进程留下 `.lock` 文件，确认引入该版本的进程已退出后可移除该文件，再用暂存的 `.part` 重试。

## 许可与供应

采用源归档自带说明列出的 CC BY 4.0，并保留原有权利标识。它允许按条款复制、分发、编辑及商业使用，原始归档和成品都保留来源，成品另标注已加工。单列第三方权利的贴图、商标、广告和可能另有规定的测绘成果按各自条款处理。工具只读取所需的几何与属性。发布时使用 [发布记录](release.json) 的署名和数据目录链接。

公开分发可能更新、撤回或中断，发布方无供给承诺。若未来采购有保障的来源，核对供货周期、可用性、故障响应、历史版本及其摘要、退订后留存、衍生作品权益和离线再分发许可。
