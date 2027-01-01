"""独立街区工坊，后台逐步制作，人工看图通过后才能发布。"""
from pathlib import Path
from dataclasses import replace
from queue import Queue, Empty
from threading import Thread
import os
import tkinter as tk
from tkinter import messagebox
from PIL import Image

from . import screen, settings, workflow


class Studio:
    def __init__(self, root):
        self.root = root
        self.config = settings.preferences()
        self.sites = workflow.choices()
        self.codes = list(self.sites) + ['']
        self.names = [v[0] for v in self.sites.values()] + ['＋  自定义经纬度']
        self.queue = Queue()
        self.busy = False
        self.photo = None
        self.map_key = self.map_preview = None
        self.frame = None
        screen.layout(self)
        self.select()
        self.update_target()
        root.protocol('WM_DELETE_WINDOW', self.close)
        root.after(100,self.poll)

    def select(self, *_):
        self.slug = self.codes[self.place.current()]
        self.extent = (500,500)
        self.size_label.config(text='500 × 500 米  ·  每格约 1 米')
        name, center = self.sites.get(self.slug, ('我的街区', ('','')))
        self.review = self.photo = self.output = None
        self.checks = [False]*3
        self.title.config(text=name if self.slug else '自定义选区')
        for field,value in zip(self.params,(name,*center)):
            field.config(state='normal')
            field.delete(0,'end')
            field.insert(0,value)
        self.stats.config(text='本地制作  ·  高画质离屏  ·  不占用游戏窗口')
        self.status('可使用原有精修，或在地图上重新框选' if self.slug else '点击地图选区或填写坐标。新地区需要下载图块。',0)
        self.controls()
        self.redraw()

    def update_target(self):
        auto = self.autosave.get()
        self.target.config(text=self.config['save'] if auto else self.config['root'])
        self.publish.config(text='通过复核并导入' if auto else '通过复核并打包')

    def controls(self):
        idle = not self.busy
        locked = self.review is not None
        self.place.config(state='readonly' if idle else 'disabled')
        for field in self.params:
            field.config(state='disabled' if not idle else 'readonly' if self.slug or locked else 'normal')
        for b in [self.import_option,self.download,self.configure,self.start,self.pick]:
            b.config(state='normal' if idle else 'disabled')
        for i,b in enumerate(self.tabs):
            b.config(state='normal' if idle and locked else 'disabled',
                     text=('✓ ' if self.checks[i] else '')+screen.TITLES[i])
        self.start.config(text='重选地点' if locked else '生成世界并自动实走')
        self.accept.config(state='normal' if idle and locked else 'disabled')
        self.heights.config(state='normal' if idle and locked else 'disabled')
        self.publish.config(state='normal' if idle and all(self.checks) else 'disabled')
        self.open.config(state='normal' if idle and self.output else 'disabled')

    def settings(self):
        def refresh():
            self.select()
            self.update_target()
        settings.edit(self.root,self.config,refresh)

    def pick_on_map(self):
        if self.busy:
            return
        from .picker import Picker
        Picker(self)

    def adjust(self):
        from .heights import edit
        edit(self)

    def status(self, text, value):
        self.state.config(text=text)
        self.progress['value'] = value

    def work(self, task, done):
        if self.busy:
            return
        self.busy = True
        self.controls()

        def run():
            def update(text, percent):
                self.queue.put((self.status, (text,percent)))
            try:
                result = task(update)
                self.queue.put((self.complete, (done,result)))
            except Exception as exc:
                self.queue.put((self.error, (str(exc),)))
        Thread(target=run, daemon=True).start()

    def poll(self):
        try:
            while True:
                callback, args = self.queue.get_nowait()
                callback(*args)
        except Empty:
            pass
        except Exception as exc:
            self.error(str(exc))
        finally:
            self.root.after(100,self.poll)

    def complete(self, done, result):
        self.busy = False
        done(result)
        self.controls()

    def error(self, text):
        self.busy = False
        self.status('未交付  ·  修正问题后可以重试',0)
        self.controls()
        messagebox.showerror('街区工坊',text,parent=self.root)

    def build(self):
        if self.review:
            self.select()
            return
        try:
            project = settings.project(self.config,self.slug,self.network.get(),[p.get() for p in self.params])
            project = replace(project,extent=self.extent)
            self.title.config(text=self.params[0].get())
        except ValueError as exc:
            self.error(str(exc))
            return
        self.work(lambda update: workflow.generate(project,update), self.ready)

    def ready(self, review):
        self.paths = review.images()
        audit, heights = workflow.gate(review.data)
        walk = audit['walk']
        self.stats.config(text=f'原生实走通过  ·  {walk["ticks"]} 次移动更新  ·  {audit["clear_entries"]} 处入口净空\n'
                          f'建筑轮廓 {heights["footprints"]}    图层或文档 {heights["source"]}    '
                          f'实测 {heights["measured"]}    估算 {heights["estimated"]}    预留 {heights["reserved"]}')
        self.review = review
        self.show(0)

    def show(self, i):
        self.index = i
        with Image.open(self.paths[i]) as img:
            self.photo = img.convert('RGB')
        for j,tab in enumerate(self.tabs):
            tab.config(bg='#bce5d5' if i==j else '#dfebe6')
        self.accept.config(text='撤销确认' if self.checks[i] else '确认此图')
        self.redraw()

    def redraw(self,*_):
        if self.frame:
            self.root.after_cancel(self.frame)
        self.frame = self.root.after(60, self.paint)

    def paint(self):
        self.frame = None
        if self.photo is None and self.preview.winfo_viewable():
            from .thumbnail import preview
            preview(self)
            return
        caption = screen.TITLES[self.index]+'   ·   点击放大' if self.photo else ''
        screen.draw(self.preview,self.photo,caption)

    def enlarge(self,*_):
        if self.photo is None:
            self.pick_on_map()
            return
        win = tk.Toplevel(self.root)
        win.title(screen.TITLES[self.index]+'   ·   Esc 返回')
        win.geometry('1100x690')
        canvas = tk.Canvas(win,bg='#122922',highlightthickness=0)
        canvas.pack(fill='both',expand=True)
        img = self.photo
        canvas.bind('<Configure>',lambda _:screen.draw(canvas,img,'1920 × 1080'))
        win.bind('<Escape>',lambda _:win.destroy())
        win.state('zoomed')

    def confirm(self):
        i = self.index
        self.checks[i] = not self.checks[i]
        self.controls()
        self.show(self.checks.index(False) if not all(self.checks) else i)
        self.status(f'已确认 {sum(self.checks)} / 3  ·  请核对地标、遮挡和夜间亮度',90)

    def deliver(self):
        try:
            target = settings.path(self.config['save']) if self.autosave.get() else None
        except ValueError as exc:
            self.error(str(exc))
            return
        self.work(lambda update:workflow.finish(self.review,self.checks,target,update),self.published)

    def published(self, path):
        self.output = path
        message = ('在游戏单人世界列表中选择此世界，必要时重新打开列表。'
                   if self.autosave.get() else '已生成独立试玩包。')
        messagebox.showinfo('交付完成',f'{message}\n\n{path}',parent=self.root)

    def open_folder(self):
        os.startfile(self.output)

    def close(self):
        if self.busy:
            messagebox.showinfo('正在制作','请等待当前工作结束，以免中断存档写入。',parent=self.root)
            return
        self.root.destroy()
