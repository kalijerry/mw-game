"""在原生世界的俯视图上定位高度待复核的楼栋。"""
import tkinter as tk
from tkinter import ttk

from PIL import Image, ImageTk

from ..production.storage import read


REASONS = {
    'height_disagreement':'周边楼高差异大',
    'insufficient_samples':'相似楼栋不足',
    'calibration_rejected':'本街区校准未通过',
    'height_out_of_range':'预测超出可用范围',
    'incomplete_footprint':'建筑轮廓不完整',
    'matches_baseline':'预测与原估算相同',
}


def location(row, size, field):
    return tuple((d/side+.5)*pixels for d,side,pixels in zip(row['center'],field,size))


def attach(pane,table,by_id,path):
    limit = min(370,max(210,table.winfo_screenwidth()-900))
    small = path.with_suffix('.small.png')
    with Image.open(small if small.is_file() else path) as src:
        field = read(path.parent/'inputs.json')['extent_m'] if small.is_file() else src.size
        size = tuple(max(1,round(side*limit/max(field))) for side in field)
        photo = ImageTk.PhotoImage(src.resize(size,Image.Resampling.LANCZOS),master=pane)
    preview = tk.Canvas(pane,width=size[0],height=size[1],highlightthickness=0,cursor='crosshair')
    preview.grid(row=0,column=6,rowspan=5,padx=(14,0))
    preview.photo = photo
    preview.create_image(0,0,image=photo,anchor='nw')
    points = {k:location(row,size,field) for k,row in by_id.items()}
    order = table.get_children()
    pending = [k for k in order if by_id[k]['method']=='footprint_width']
    for k in pending:
        x,y = points[k]
        preview.create_oval(x-2,y-2,x+2,y+2,outline='white',fill='#c54719')

    def mark(*_):
        preview.delete('mark')
        if table.selection():
            x,y = points[table.selection()[0]]
            for color,width in [('white',5),('#0048bc',3)]:
                preview.create_oval(x-8,y-8,x+8,y+8,outline=color,width=width,tags='mark')

    def select(event):
        keys = table.get_children()
        if keys:
            k = min(keys,key=lambda i:(points[i][0]-event.x)**2+(points[i][1]-event.y)**2)
            table.selection_set(k)
            table.see(k)

    only = tk.BooleanVar(pane,False)
    def toggle():
        keys = pending if only.get() else order
        table.selection_remove(*table.selection())
        table.set_children('',*keys)
        if keys:
            table.selection_set(keys[0])
            table.see(keys[0])

    table.bind('<<TreeviewSelect>>',mark,add='+')
    preview.bind('<Button-1>',select)
    ttk.Checkbutton(pane,text=f'只看橙点 · 轮廓估算 {len(pending)} 栋',variable=only,
                    command=toggle).grid(row=5,column=6,sticky='w',padx=(14,0))
    ttk.Label(pane,text='点击俯视图可定位列表中最近的楼栋中心，蓝圈标出当前选择。').grid(
        row=5,column=0,columnspan=5,sticky='w')
