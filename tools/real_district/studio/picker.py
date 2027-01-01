"""从缓存和世界地图直接定位，交付选中的中心与米制范围。"""
from pathlib import Path
from queue import Empty, Queue
from threading import Thread
import tkinter as tk
from tkinter import ttk

from ..atlas import ATTRIBUTION
from . import places, screen, workflow
from .map_canvas import MapCanvas
from .viewport import Area


class Picker:
    def __init__(self,app):
        self.app = app
        self.root = top = tk.Toplevel(app.root)
        top.title('地图选区  ·  街区工坊')
        top.geometry('1150x745')
        top.minsize(900,650)
        top.transient(app.root)
        top.grab_set()
        top.bind('<Escape>',lambda e:top.destroy())
        self.online = tk.BooleanVar(top,app.network.get())
        self.rootdir = Path(app.config['root'])
        self.answers = Queue()
        self.serial = 0
        self.favorite = app.slug
        self.name = app.params[0].get()
        try:
            center = tuple(float(f.get()) for f in app.params[1:])
            area = Area(center,app.extent)
            if not area.valid:
                raise ValueError
        except ValueError:
            area = Area(next(iter(app.sites.values()))[1])
        self.layout()
        self.map = MapCanvas(self.panel,area,self.rootdir/'tiles',self.online,
                             self.changed,self.message.set)
        self.choose_mode('box')
        self.fill([(name,point,key) for key,(name,point) in app.sites.items()])
        self.timer = top.after(90,self.poll)
        top.bind('<Destroy>',self.close,add='+')

    def close(self,event):
        if event.widget == self.root:
            self.root.after_cancel(self.timer)

    def layout(self):
        header = tk.Frame(self.root,bg=screen.INK,padx=19,pady=11)
        header.pack(fill='x')
        screen.label(header,'地图选区',15,'white',True).pack(side='left')
        screen.label(header,'    /    每格约 1 米    ·    城市分块并行    ·    按可用资源制作',
                     10,'#bae1cf').pack(side='left')
        self.network = tk.Checkbutton(header,text='允许下载底图和城市索引',fg='white',
                            selectcolor=screen.TEAL,bg=screen.INK,activebackground=screen.INK,
                            activeforeground='white',variable=self.online,command=self.refresh)
        self.network.pack(side='right')
        screen.button(header,'历史选区',self.history).pack(side='right',padx=8)
        side = tk.Frame(self.root,bg='white',width=284,padx=15,pady=14)
        side.pack(side='left',fill='y')
        side.pack_propagate(False)
        screen.label(side,'地点与城市',12,bold=True).pack(fill='x')
        row = tk.Frame(side,bg='white')
        row.pack(fill='x',pady=(8,3))
        self.search = ttk.Entry(row,width=14)
        self.search.pack(side='left',fill='x',expand=True,ipady=4)
        self.search.bind('<Return>',lambda _:self.find())
        screen.button(row,'搜索',self.find).pack(side='right',padx=(4,0))
        self.hint = screen.label(side,'可搜索中文、拼音或本地名称',9,screen.MUTED)
        self.hint.pack(fill='x',pady=(0,5))
        listing = tk.Frame(side,bg=screen.BG)
        listing.pack(fill='both',expand=True,pady=(0,8))
        scroll = ttk.Scrollbar(listing)
        scroll.pack(side='right',fill='y')
        self.results = tk.Listbox(listing,yscrollcommand=scroll.set,bd=0,highlightthickness=0,
                                  activestyle='none',exportselection=False,
                                  bg=screen.BG,fg=screen.INK,selectbackground=screen.TEAL,height=8)
        scroll.config(command=self.results.yview)
        self.results.pack(fill='both',expand=True)
        self.results.bind('<<ListboxSelect>>',self.locate)
        screen.label(side,'选区范围',11,bold=True).pack(fill='x')
        self.summary = screen.label(side,size=15,color=screen.TEAL,bold=True)
        self.summary.pack(fill='x',pady=4)
        self.info = screen.label(side,size=9,color=screen.MUTED,wraplength=245,justify='left',height=3)
        self.info.pack(fill='x')
        quick = tk.Frame(side,bg='white')
        quick.pack(fill='x',pady=(3,9))
        for side_m in (500,1000,2000,4000,20000):
            title = '500 m' if side_m==500 else f'{side_m//1000} km'
            preset = screen.button(quick,title,lambda n=side_m:self.center_box(n))
            preset.config(padx=2)
            preset.pack(side='left',expand=True,fill='x',padx=2)
        self.accept = screen.button(side,'使用选区',lambda:self.confirm(False))
        self.accept.pack(fill='x')
        self.build = screen.button(side,'生成选中的世界',lambda:self.confirm(True),True)
        self.build.pack(fill='x',pady=(7,3))
        for button in (self.accept,self.build):
            button.config(state='disabled')
        right = tk.Frame(self.root,bg=screen.BG)
        right.pack(side='left',fill='both',expand=True)
        bar = tk.Frame(right,bg=screen.BG,padx=12,pady=9)
        bar.pack(fill='x')
        self.modes = {}
        for key,title in [('box','框选'),('pan','平移')]:
            b = screen.button(bar,title,lambda k=key:self.choose_mode(k))
            b.pack(side='left',padx=(0,5))
            self.modes[key] = b
        for title,action in [('＋',lambda:self.map.zoom(1)),('－',lambda:self.map.zoom(-1)),
                             ('定位选框',self.focus),('刷新',self.refresh)]:
            screen.button(bar,title,action).pack(side='right',padx=(5,0))
        self.message = tk.StringVar(self.root,'准备底图')
        screen.label(right,textvariable=self.message,size=10,color=screen.TEAL).pack(fill='x',padx=14,pady=(0,8))
        credit = f'{ATTRIBUTION}   ·   {places.CREDIT}'
        screen.label(right,credit,8,screen.MUTED,wraplength=600,justify='left').pack(
            side='bottom',fill='x',padx=12,pady=6)
        self.panel = tk.Frame(right,bg=screen.BG)
        self.panel.pack(fill='both',expand=True)

    def choose_mode(self,key):
        self.map.mode = key
        self.map.canvas.config(cursor='fleur' if key=='pan' else 'crosshair')
        for k,b in self.modes.items():
            b.config(bg=screen.TEAL if key==k else '#dfebe6',fg='white' if key==k else screen.TEAL)

    def focus(self):
        self.map.locate(self.map.area if self.map.area.valid else Area(self.map.area.center))

    def center_box(self,side_m):
        self.map.locate(Area(self.map.view.center,(side_m,side_m)))
        self.choose_mode('box')

    def changed(self,area,visible,ready):
        self.summary.config(text=area.label,fg=screen.TEAL if area.valid else '#ac4327')
        preset = self.app.sites.get(self.favorite)
        if not area.valid:
            msg = area.error
        elif not visible:
            msg = '选框已在视野外。请重新框选，或点击定位选框。'
        elif preset and area == Area(preset[1]):
            msg = '预设街区，保留原有地标和精修。'
        else:
            note = ('密集城区会占用更多资源。' if max(area.extent)>500
                    else '按路网生成新街区，可回工坊改名。')
            msg = f'{area.cost}\n{note}'
        self.info.config(text=msg)
        state = 'normal' if area.valid and visible and ready else 'disabled'
        self.build.config(state=state)
        self.accept.config(state=state)

    def fill(self,rows):
        self.matches = rows
        self.results.delete(0,'end')
        for title,point,slug in rows:
            if isinstance(point,Area):
                self.results.insert('end',f'  {title}  ·  {point.label}')
            else:
                self.results.insert('end',('  街区    ' if slug else '  城市    ')+title)

    def locate(self,_):
        if not self.results.curselection():
            return
        title,center,slug = self.matches[self.results.curselection()[0]]
        if isinstance(center,Area):
            self.favorite,self.name = '',title
            self.map.locate(center)
        else:
            self.favorite,self.name = slug,title.split('  ·  ')[0]
            self.map.locate(Area(center),None if slug else 14)
        self.choose_mode('box')

    def history(self):
        self.serial += 1
        serial = self.serial
        self.hint.config(text='正在读取已保存的选区…')
        self.fill([])
        def load():
            try:
                rows = [(n,Area(point,size),'') for n,point,size in workflow.history(self.rootdir)]
                msg = '选择范围后可复用已完成的分块' if rows else '本地尚无已保存选区'
            except OSError:
                rows,msg = [],'无法读取制作目录'
            self.answers.put((serial,rows,msg))
        Thread(target=load,daemon=True).start()

    def find(self):
        self.serial += 1
        serial,query,online = self.serial,self.search.get().strip(),self.online.get()
        sites = self.app.sites
        if not query:
            self.fill([(n,p,k) for k,(n,p) in sites.items()])
            self.hint.config(text='选择已有的街区')
            return
        self.hint.config(text='正在查询城市索引…')
        def work():
            try:
                rows = places.results(query,sites,self.rootdir,online)
                msg = '点击名称定位' if rows else '无匹配。可联网补索引或换关键词。'
            except Exception:
                msg = '城市索引不可用，请检查网络后重试。'
                rows = [(n,p,k) for k,(n,p) in sites.items() if query in n]
            self.answers.put((serial,rows,msg))
        Thread(target=work,daemon=True).start()

    def poll(self):
        try:
            serial,rows,msg = self.answers.get_nowait()
            if serial == self.serial:
                self.fill(rows)
                self.hint.config(text=msg)
        except Empty:
            pass
        self.timer = self.root.after(90,self.poll)

    def refresh(self):
        self.map.refresh()

    def confirm(self,generate):
        area = self.map.area
        if str(self.accept['state']) != 'normal' or not area.valid or self.map.loaded != self.map.view:
            return
        app = self.app
        preset = app.sites.get(self.favorite)
        keep = preset and area == Area(preset[1])
        app.place.current(app.codes.index(self.favorite) if keep else len(app.sites))
        app.select()
        if not keep:
            name = self.name+'周边' if preset else self.name
            for field,value in zip(app.params,(name,*area.center)):
                field.delete(0,'end')
                field.insert(0,str(value))
            app.extent = area.extent
            app.size_label.config(text=area.label+'  ·  每格约 1 米')
            app.status('已选择地图范围，可直接生成',0)
            app.title.config(text=name)
            app.redraw()
        app.network.set(self.online.get())
        self.root.destroy()
        if generate:
            app.build()
