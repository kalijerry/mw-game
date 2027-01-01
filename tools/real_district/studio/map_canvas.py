"""独立地图画布。仅保留最新视口需要的重绘，慢请求不得覆盖后续选区。"""
from dataclasses import replace
from queue import Empty, Queue
from threading import Thread
import tkinter as tk

from PIL import ImageTk

from ..atlas import render
from ..atlas.projection import meters_per_pixel
from . import screen
from .viewport import Area, View


def outline(canvas, view, area):
    canvas.delete('extent')
    x,y,a,b = view.bounds(area)
    w,h = view.size
    color = '#006c57' if area.valid else '#bd4528'
    if a < 0 or b < 0 or x > w or y > h:
        return False
    common = dict(tags='extent')
    canvas.create_rectangle(x,y,a,b,outline='white',width=6,**common)
    canvas.create_rectangle(x,y,a,b,outline=color,width=3,**common)
    for i,j in ((x,y),(x,b),(a,y),(a,b)):
        canvas.create_rectangle(i-4,j-4,i+4,j+4,fill='white',outline=color,width=2,**common)
    cx = max(106,min(w-106,(x+a)/2))
    cy = min(h-18,max(17,y-16))
    canvas.create_rectangle(cx-98,cy-13,cx+98,cy+13,fill=color,outline='',**common)
    canvas.create_text(cx,cy,text=area.label,fill='white',font=(screen.FONT,10,'bold'),**common)
    return True


class MapCanvas:
    def __init__(self, parent, area, cache, online, changed, status):
        self.canvas = c = tk.Canvas(parent,bg='#dfe8e2',cursor='crosshair',highlightthickness=0)
        c.pack(fill='both',expand=True)
        self.cache, self.online, self.area = cache,online,area
        self.changed, self.status = changed,status
        self.view = View(area.center,area.fit((760,575)),(760,575))
        self.mode = 'box'
        self.task = self.wait = self.pending = self.gesture = None
        self.answers = Queue()
        self.serial = 0
        self.loaded = None
        self.initial = True
        c.bind('<Configure>',self.resize)
        c.bind('<MouseWheel>',self.wheel)
        for key in (1,3):
            c.bind(f'<ButtonPress-{key}>',self.begin)
            c.bind(f'<B{key}-Motion>',self.move)
            c.bind(f'<ButtonRelease-{key}>',self.end)
        self.timer = c.after(45,self.poll)
        c.bind('<Destroy>',self.stop)

    def stop(self,event):
        self.canvas.after_cancel(self.timer)
        if self.wait:
            self.canvas.after_cancel(self.wait)

    def resize(self,event):
        size = event.width,event.height
        if min(size) < 20:
            return
        self.view = replace(self.view,size=size)
        if self.initial:
            self.initial = False
            self.locate(self.area)
        else:
            self.refresh()

    def locate(self,area,zoom=None):
        self.area = area
        self.view = replace(self.view,center=area.center,zoom=zoom or area.fit(self.view.size))
        self.refresh()

    def refresh(self):
        self.loaded = None
        self.serial += 1
        self.pending = None
        if self.wait:
            self.canvas.after_cancel(self.wait)
        self.wait = self.canvas.after(140,self.request)
        self.status('正在绘制地图…')
        self.canvas.delete('all')
        self.decorate()

    def request(self):
        self.wait = None
        self.pending = (self.serial,self.view,self.online.get())
        self.launch()

    def launch(self):
        if self.task or not self.pending:
            return
        serial,view,online = self.pending
        self.pending = None

        def work():
            try:
                image, missing = render(self.cache,view.center,view.zoom,view.size,online)
                error = None
            except Exception as exc:
                image,missing,error = None,0,str(exc)
            self.answers.put((serial,image,missing,error))
        self.task = Thread(target=work,daemon=True)
        self.task.start()

    def poll(self):
        try:
            serial,image,missing,error = self.answers.get_nowait()
            self.task = None
            if serial == self.serial:
                if image is None:
                    self.loaded = None
                    self.status('底图不可用 · '+error[:85])
                else:
                    self.canvas.delete('all')
                    self.photo = ImageTk.PhotoImage(image,master=self.canvas)
                    self.canvas.create_image(0,0,image=self.photo,anchor='nw',tags='map')
                    self.loaded = self.view
                    if missing:
                        hint = '点刷新补图' if self.online.get() else '可勾选联网补图'
                        self.status(f'视野内缺少 {missing} 块精细底图，{hint}')
                    else:
                        self.status('左键框选或单击定位，右键拖动地图，滚轮缩放')
                self.decorate()
            self.launch()
        except Empty:
            pass
        finally:
            self.timer = self.canvas.after(45,self.poll)

    def decorate(self):
        c = self.canvas
        c.delete('scale')
        w,h = self.view.size
        mpp = meters_per_pixel(self.view.center[0],self.view.zoom)
        distance = max(d*10**n for d in (1,2,5) for n in range(9) if d*10**n <= mpp*124)
        length = distance/mpp
        text = f'{distance//1000} km' if distance >= 1000 else f'{distance} m'
        c.create_rectangle(10,h-52,37+length,h-10,fill='white',outline='',tags='scale')
        c.create_text(20,h-39,text=text,anchor='w',fill=screen.INK,tags='scale')
        c.create_line(20,h-27,20,h-21,20+length,h-21,20+length,h-27,width=2,fill=screen.INK,tags='scale')
        visible = outline(c,self.view,self.area)
        self.changed(self.area,visible,self.loaded == self.view and not self.gesture)

    def zoom(self,delta,point=None):
        if self.gesture:
            return
        pivot = point or tuple(d/2 for d in self.view.size)
        self.view = self.view.scale(delta,pivot)
        self.refresh()

    def wheel(self,event):
        self.zoom(1 if event.delta>0 else -1,(event.x,event.y))

    def begin(self,event):
        point = (event.x,event.y)
        pan = event.num == 3 or self.mode == 'pan'
        self.gesture = point,self.area,self.view,pan
        if pan:
            self.serial += 1
            self.pending = None
            if self.wait:
                self.canvas.after_cancel(self.wait)
                self.wait = None
            self.canvas.config(cursor='fleur')

    def move(self,event):
        if not self.gesture:
            return
        (sx,sy),initial,view,pan = self.gesture
        if pan:
            self.view = view.pan(event.x-sx,event.y-sy)
            if self.loaded == view:
                self.canvas.coords('map',event.x-sx,event.y-sy)
        else:
            self.area = view.drag((sx,sy),(event.x,event.y),initial)
        self.decorate()

    def end(self,event):
        if not self.gesture:
            return
        pan = self.gesture[3]
        self.move(event)
        self.gesture = None
        self.canvas.config(cursor='crosshair' if self.mode=='box' else 'fleur')
        if pan:
            self.refresh()
        elif self.view.zoom < 14 and self.area.valid:
            self.locate(self.area)
        else:
            self.decorate()
