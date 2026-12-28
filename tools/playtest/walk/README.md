# 按玩家的手法走一遍设备

两个离屏的桌面客户端连独立服务端，中间经过一层加了往返延迟的 UDP 中转。
建世界、进服点的是界面按钮，摆放、开窗、投料、关窗、拆除都是虚拟显示器上的真鼠标真按键；
指令只用来发料、清背包、调时间和把人传回原位。出滚动版之前跑一次。

每台设备查这些：右键摆得下、开窗后控件不出屏不叠在一起、Shift 点击不把用不上的东西
塞进机器、第二个人能同时开、E 和 Esc 都关得掉、潜行右键、左键拆回原物。
脚本查不出画面好不好看、提示说得清不清楚，这些要翻 `shots/` 里的截图。

## 跑法

```bash
apt-get install -y xvfb xdotool mesa-vulkan-drivers libvulkan1 libxkbcommon-x11-0 \
  libxcursor1 libxi6 libxrandr2 fonts-wqy-zenhei libasound2-dev libudev-dev pkg-config
(cd client && cargo build --release -p mw-desktop)
(cd network && cargo build --release && cargo build --release --example weak_line)
python3 tools/playtest/walk/run.py --out /tmp/walk
python3 tools/playtest/walk/run.py --out /tmp/walk2 --only chest,furnace
```

`--out` 要是空目录。结果在 `report.json`，有任何一条问题时退出码为 1。
一台设备约一分钟，全部跑完约四十分钟，用软件渲染，帧数不作数。
