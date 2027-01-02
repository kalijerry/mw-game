"""界面布局和图片预览。主线程只更新控件，制作流程在后台执行。"""
import tkinter as tk
from tkinter import font, ttk
from PIL import Image, ImageTk, ImageOps

BG, INK, MUTED, TEAL = '#f1f4f3', '#17342e', '#526b65', '#006e56'
ERROR = '#9c3c2f'
FONT = ''
TITLES = ('日间街面','鸟瞰','夜景')


def label(parent, text='', size=10, color=INK, bold=False, **kwargs):
    return tk.Label(parent, text=text, font=(FONT,size,'bold' if bold else 'normal'),
                    fg=color, bg=parent.cget('background'), bd=0, anchor='w', **kwargs)


def button(parent, text, action, primary=False):
    bg,fg = (TEAL,'white') if primary else ('#dfebe6',TEAL)
    return tk.Button(parent,text=text,command=action,font=(FONT,10,'bold'),relief='flat',
                     bg=bg,fg=fg,activebackground='#b7dfcf',activeforeground=INK,
                     disabledforeground='#92aaa1',cursor='hand2',bd=0,padx=12,pady=8)


def layout(app):
    global FONT
    root = app.root
    FONT = font.nametofont('TkDefaultFont',root=root).actual('family')
    root.title('街区工坊  ·  mw-game')
    root.minsize(940,655)
    root.geometry('1060x725')
    root.configure(bg=BG)
    root.option_add('*Font',(FONT,10))
    top = tk.Frame(root,bg=INK,padx=24,pady=13)
    top.pack(fill='x')
    label(top,'街区工坊',16,'white',True).pack(side='left')
    label(top,'    /    现实街区    ·    单人世界',10,'#abcac0').pack(side='left')
    app.configure = button(top,'路径设置',app.settings)
    app.configure.pack(side='right')
    app.share = button(top,'导出公开地图包',app.export_map)
    app.share.pack(side='right',padx=(10,0))
    app.heights = button(top,'逐栋高度',app.adjust)
    app.heights.pack(side='right',padx=10)
    body = tk.Frame(root,bg=BG)
    body.pack(fill='both',expand=True,padx=20,pady=18)
    left = tk.Frame(body,bg='white',padx=18,pady=16,width=305)
    left.pack(side='left',fill='y',padx=(0,15))
    left.pack_propagate(False)
    site = tk.Frame(left,bg='white')
    site.pack(fill='x',pady=(0,8))
    label(site,'01   选择地点',12,bold=True).pack(side='left')
    app.pick = button(site,'地图选区',app.pick_on_map,True)
    app.pick.pack(side='right')
    app.place = ttk.Combobox(left,state='readonly',values=app.names,height=16)
    app.place.pack(fill='x',ipady=3)
    app.place.current(0)
    app.place.bind('<<ComboboxSelected>>',app.select)
    app.params = []
    for name in ('世界名称','纬度','经度'):
        row = tk.Frame(left,bg='white')
        row.pack(fill='x',pady=(9,0))
        label(row,name,width=9,color=MUTED).pack(side='left')
        field = ttk.Entry(row,width=16)
        field.pack(fill='x',expand=True,ipady=3)
        app.params.append(field)
        field.bind('<KeyRelease>',app.redraw)
    app.size_label = label(left,'500 × 500 米  ·  每格约 1 米',9,MUTED)
    app.size_label.pack(fill='x',pady=(10,7))
    app.network = tk.BooleanVar()
    app.download = tk.Checkbutton(left,text='允许下载缺少的地图图块',anchor='w',
                                  bg='white',variable=app.network,fg=INK)
    app.download.pack(fill='x')
    app.start = button(left,'生成世界并自动实走',app.build,True)
    app.start.pack(fill='x',pady=12)
    ttk.Separator(left).pack(fill='x',pady=4)
    label(left,'02   复核与导入',12,bold=True).pack(fill='x',pady=(12,6))
    app.autosave = tk.BooleanVar(value=True)
    app.import_option = tk.Checkbutton(left,text='复核通过后自动导入游戏',anchor='w',bg='white',
                                       variable=app.autosave,fg=INK,command=app.update_target)
    app.import_option.pack(fill='x')
    app.target = label(left,size=9,color=MUTED,wraplength=262,justify='left')
    app.target.pack(fill='x',pady=(5,9))
    app.publish = button(left,'通过复核并导入',app.deliver,True)
    app.publish.pack(fill='x')
    app.open = button(left,'打开成品目录',app.open_folder)
    app.open.pack(fill='x',pady=7)
    right = tk.Frame(body,bg=BG)
    right.pack(side='left',fill='both',expand=True)
    app.title = label(right,size=16,bold=True)
    app.title.pack(fill='x',pady=(0,9))
    status = tk.Frame(right,bg=BG)
    status.pack(side='bottom',fill='x')
    activity = tk.Frame(status,bg='#e3eee9',padx=12,pady=8)
    activity.pack(side='bottom',fill='x')
    headline = tk.Frame(activity,bg=activity.cget('bg'))
    headline.pack(fill='x')
    app.percent = label(headline,size=11,color=TEAL,bold=True)
    app.percent.pack(side='right',padx=(10,0))
    app.state = label(headline,color=TEAL,bold=True,wraplength=550,justify='left')
    app.state.pack(side='left',fill='x',expand=True)
    headline.bind('<Configure>',lambda event: app.state.config(wraplength=max(120,event.width-64)))
    app.progress = ttk.Progressbar(activity,maximum=100,mode='determinate')
    app.progress.pack(fill='x',pady=(5,3))
    app.timing = label(activity,size=9,color=MUTED)
    app.timing.pack(fill='x')
    app.stats = label(status,color=MUTED,wraplength=540,justify='left')
    app.stats.pack(fill='x',side='bottom',pady=(6,8))
    controls = tk.Frame(status,bg=BG)
    controls.pack(fill='x',side='bottom')
    app.tabs = []
    for i,name in enumerate(TITLES):
        tab = button(controls,name,lambda n=i: app.show(n))
        tab.pack(side='left',padx=(0,6))
        app.tabs.append(tab)
    app.accept = button(controls,'确认此图',app.confirm,True)
    app.accept.pack(side='right')
    app.preview = tk.Canvas(right,bg='#122922',bd=0,highlightthickness=0)
    app.preview.pack(fill='both',expand=True,pady=(0,10))
    app.preview.bind('<Configure>',app.redraw)
    app.preview.bind('<Map>',app.redraw)
    app.preview.bind('<Button-1>',app.enlarge)


def draw(canvas, image, caption):
    w,h = canvas.winfo_width(), canvas.winfo_height()
    if min(w,h) < 8:
        return
    canvas.delete('all')
    if image is None:
        for x in range(0,w,35):
            canvas.create_line(x,0,x,h,fill='#1d3933')
        for y in range(0,h,35):
            canvas.create_line(0,y,w,y,fill='#1d3933')
        cx,cy = w/2,h/2-32
        for s in (0,11,22):
            canvas.create_polygon(cx-46,cy+s,cx,cy+s-22,cx+46,cy+s,cx,cy+s+22,
                                  fill='#22664f' if s == 0 else '',outline='#7de4bb',width=2)
        canvas.create_text(cx,cy+84,text='点击打开地图，拖动框选街区',fill='#c8e6db',font=(FONT,11))
        return
    canvas.photo = ImageTk.PhotoImage(ImageOps.contain(image,(w,h),Image.Resampling.LANCZOS))
    canvas.create_image(w/2,h/2,image=canvas.photo)
    canvas.create_rectangle(12,12,164,41,fill='#122922',outline='')
    canvas.create_text(22,26,text=caption,fill='white',anchor='w',font=(FONT,9))
