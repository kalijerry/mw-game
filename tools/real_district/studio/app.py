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
from .activity import Activity


class Studio:
    def __init__(self, root):
        self.root = root
        self.config = settings.preferences()
        self.sites = workflow.choices()
        self.codes = list(self.sites) + ['']
        self.names = [v[0] for v in self.sites.values()] + ['＋  自定义经纬度']
        self.queue = Queue()
        self.busy = False
        self.activity = None
        self.display = None
        self.timing_text = ''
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
        self.show_timing('')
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
        self.share.config(state='normal' if idle and locked and all(self.checks) else 'disabled')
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

    def status(self, text, value, *, failed=False):
        display = text, value, self.busy, failed
        if display == self.display:
            return
        self.display = display
        self.state.config(text=text, fg=screen.ERROR if failed else screen.TEAL)
        self.percent.config(text='失败' if failed else f'{int(value)}%' if self.busy or value else '',
                            fg=screen.ERROR if failed else screen.TEAL)
        self.progress['value'] = value

    def show_timing(self, text):
        if text != self.timing_text:
            self.timing.config(text=text)
            self.timing_text = text

    def work(self, task, done, text, percent):
        if self.busy:
            return
        activity = Activity(text, percent)
        self.activity = activity, done
        self.busy = True
        self.controls()
        self.status(text, percent)
        self.show_timing(activity.timing(activity.snapshot()[0], True))
        try:
            Thread(target=activity.run, args=(task,), daemon=True).start()
        except RuntimeError as exc:
            self.error(str(exc))

    def poll_activity(self):
        if self.activity is None:
            return
        activity, done = self.activity
        progress, result = activity.snapshot()
        self.show_timing(activity.timing(progress, result is None))
        if result is None:
            if progress.percent < 100:
                self.status(progress.text, progress.percent)
            return
        self.activity = None
        if result.error is not None:
            self.error(result.error)
        else:
            self.complete(done, result.value)

    def poll(self):
        try:
            try:
                self.poll_activity()
            except Exception as exc:
                self.error(str(exc) or type(exc).__name__)
            while True:
                callback, args = self.queue.get_nowait()
                callback(*args)
        except Empty:
            pass
        finally:
            self.root.after(100,self.poll)

    def complete(self, done, result):
        self.busy = False
        done(result)
        self.controls()

    def error(self, text):
        self.busy = False
        self.activity = None
        self.status('任务失败，可修正后重试', 0, failed=True)
        self.controls()
        messagebox.showerror('街区工坊',text,parent=self.root)

    def build(self):
        if self.review:
            self.select()
            return
        self.show_timing('')
        try:
            project = settings.project(self.config,self.slug,self.network.get(),[p.get() for p in self.params])
            project = replace(project,extent=self.extent)
            self.title.config(text=self.params[0].get())
        except ValueError as exc:
            self.error(str(exc))
            return
        self.work(lambda update: workflow.generate(project,update), self.ready, '准备生成街区', 0)

    def ready(self, review):
        self.paths = review.images()
        audit, heights = workflow.gate(review.data)
        walk = audit['walk']
        self.show(0)
        self.stats.config(text=f'原生实走通过  ·  {walk["ticks"]} 次移动更新  ·  {audit["clear_entries"]} 处入口净空\n'
                          f'建筑轮廓 {heights["footprints"]}    图层或文档 {heights["source"]}    '
                          f'实测 {heights["measured"]}    估算 {heights["estimated"]}    预留 {heights["reserved"]}')
        self.review = review
        self.status('等待逐图复核', 90)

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
        self.show_timing('')
        try:
            target = settings.path(self.config['save']) if self.autosave.get() else None
        except ValueError as exc:
            self.error(str(exc))
            return
        self.work(lambda update:workflow.finish(self.review,self.checks,target,update),
                  self.published, '准备交付街区', 90)

    def export_map(self):
        if not messagebox.askokcancel('导出公开地图包',
                '将公开世界名称、选区坐标、生成图层和精修记录。请确认自制内容可公开使用。\n'
                '工坊会联网核对高程图块来源，只在本地打包，不会上传或改动游戏存档。',
                parent=self.root):
            return
        self.work(lambda update: workflow.export_map(self.review, self.checks, update),
                  self.exported, '准备公开地图包', 0)

    def exported(self, path):
        self.output = path
        self.status('已导出公开地图包，尚未上传', 100)
        messagebox.showinfo('地图包已就绪',
            f'已生成试玩存档、署名、许可清单、离线重建资料和校验值。\n请复核后再公开。\n\n{path}',
            parent=self.root)

    def published(self, path):
        self.output = path
        self.status('交付完成', 100)
        message = ('在游戏单人世界列表中选择此世界，必要时重新打开列表。'
                   if self.autosave.get() else '已生成独立试玩包。')
        messagebox.showinfo('交付完成',f'{message}\n\n{path}',parent=self.root)

    def open_folder(self):
        os.startfile(self.output)

    def close(self):
        if self.busy:
            self.root.iconify()
            return
        self.root.destroy()
