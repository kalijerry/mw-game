# 街区地表

`generate(world, data)` 接收规范化后的高程三角形、道路及建筑平面轮廓。按格心插值，写入每列的最高实心格和路面类别。石层自 Y=0 起，上覆两格土和表面。交通面属性区分机动车道、人行道和广场。在缺少细分的路段补一格步行边带，灰色格标示相邻路缘。过街表面与相邻落脚格做局部整平，连通的铺装路面相邻高差至多一格。桥面投影可识别时从地面铺装中剔除。

首版冻结选区使用站前广场的源步行面和自绘广场轮廓，保留连向两侧支路的通道。主对角线依照车站出口和交叉口的公开位置关系放置。第二条对角线为可玩路线，采用自绘标线。归档中可用的其余标线取自设施图层。 [站前位置参考](https://www.japan.travel/en/spot/2177/) · [交叉口地图与照片](https://commons.wikimedia.org/wiki/Category:Shibuya_Crossing)

```sh
python3 -B -m unittest discover -s tools/real_district/streets/tests
python3 -B -m tools.real_district.streets /path/to/district.json /path/to/overview.png
python3 -B -m tools.real_district.streets /path/to/district.json /path/to/intersection.png --view -45 55
```

俯视图以深灰表示车道、浅灰表示人行道、米色表示站前广场、白色表示标线、棕色表示建筑轮廓。其余区域用绿色深浅表示高程。坐标 Z 向下，图上每个像素对应一格。
