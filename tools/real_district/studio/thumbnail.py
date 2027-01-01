"""制作前在主窗口显示已有底图，不触发下载。"""
from pathlib import Path
from threading import Thread

from PIL import ImageDraw

from ..atlas import ATTRIBUTION, render
from . import screen
from .viewport import Area, View


def preview(app):
    try:
        area = Area(tuple(float(field.get()) for field in app.params[1:]),app.extent)
        if not area.valid:
            raise ValueError
    except ValueError:
        app.map_key = app.map_preview = None
        screen.draw(app.preview,None,'')
        return
    key = Path(app.config['root'])/'tiles',area
    if key != app.map_key:
        app.map_key,app.map_preview = key,None
        Thread(target=fetch,args=(app,key),daemon=True).start()
    screen.draw(app.preview,app.map_preview,'点击地图重新框选')
    if app.map_preview:
        app.preview.create_text(10,app.preview.winfo_height()-10,anchor='sw',text=ATTRIBUTION,
                                font=(screen.FONT,8),fill='white',tags='credit')
        bounds = app.preview.bbox('credit')
        app.preview.create_rectangle(*bounds,fill=screen.INK,outline=screen.INK,width=5,tags='bg')
        app.preview.tag_raise('credit')


def fetch(app,key):
    cache,area = key
    size = (920,506)
    view = View(area.center,area.fit(size),size)
    try:
        image,missing = render(cache,view.center,view.zoom,size,False)
        if missing and image.getextrema()[0][0] == image.getextrema()[0][1]:
            return
        draw = ImageDraw.Draw(image)
        bounds = view.bounds(area)
        draw.rectangle(bounds,outline='white',width=7)
        draw.rectangle(bounds,outline=screen.TEAL,width=4)
    except Exception:
        return
    def ready():
        if key == app.map_key and app.photo is None:
            app.map_preview = image
            app.redraw()
    app.queue.put((ready,()))
