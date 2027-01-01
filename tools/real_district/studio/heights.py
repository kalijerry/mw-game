"""按实际轮廓校正高度。只修改工作目录里的本地覆盖记录。"""
from pathlib import Path
from tempfile import NamedTemporaryFile
from tkinter import StringVar, Toplevel, messagebox, ttk
import json
import os

from ..production.storage import read
from ..regions.height_evidence import corrections


KINDS = {'有记录的高度':'documented','实测':'measured','估算':'estimate'}
METHODS = {'reserved':'精修预留','render_height':'地图图层','footprint_width':'轮廓估算',
           'context_height':'周边估算','supplemental_override':'补充资料',
           'neighbor':'邻域估算','floor_count':'层数换算','manual_estimate':'人工估算',
           'measured':'实测','documented_height':'资料校正'}


def override(file, row, value, kind, reference, original):
    current = read(file) if file.exists() else {}
    if current != original:
        raise ValueError('其他窗口已更改校正值，请重新生成后再编辑')
    key = row['id']
    if value is None:
        current.pop(key,None)
    else:
        item = dict(footprint_sha256=row['footprint_sha256'], kind=kind, reference=reference,
                    height_m=float(value))
        corrections(dict(building_heights={key:item}),{key:row['footprint_sha256']})
        current[key] = item
    file.parent.mkdir(parents=True,exist_ok=True)
    with NamedTemporaryFile('w',dir=file.parent,encoding='utf-8',delete=False) as tmp:
        json.dump(current,tmp,ensure_ascii=False,indent=2,allow_nan=False)
    Path(tmp.name).replace(file)


def edit(app):
    from . import plot_map
    review = app.review
    rows = read(review.data/'height-report.json')['buildings']
    path = review.args.heights
    original = read(path) if path.exists() else {}
    win = Toplevel(app.root)
    win.title('逐栋高度  ·  X 向东，Z 向南')
    win.transient(app.root)
    pane = ttk.Frame(win,padding=16)
    pane.pack(fill='both',expand=True)
    fields = ['轮廓编号','中心 X / Z','采用高度（米）','依据','手动校正']
    table = ttk.Treeview(pane,columns=fields,show='headings',height=14,selectmode='browse')
    bar = ttk.Scrollbar(pane,orient='vertical',command=table.yview)
    table.config(yscrollcommand=bar.set)
    table.grid(row=0,column=0,columnspan=5,sticky='nsew')
    bar.grid(row=0,column=5,sticky='ns')
    pane.rowconfigure(0,weight=1)
    pane.columnconfigure(2,weight=1)
    for key,width in zip(fields,[120,200,125,118,100]):
        table.heading(key,text=key)
        table.column(key,width=width,anchor='center')
    by_id = {r['id']:r for r in rows}
    for r in sorted(rows,key=lambda r:(r['method']!='footprint_width',r['confidence']!='low')):
        key = r['id']
        method = METHODS.get(r['method'],r['method'])
        if r['method'] == 'supplemental_override':
            method = {'manual_estimate':'外部估算','floor_count':'外部层数换算'}.get(
                r['supplemental_method'],'外部资料')
            if r.get('evidence',{}).get('reference','').startswith('spatial_bias_v1/'):
                method = '街区校准估算'
        table.insert('','end',iid=key,values=(key,' / '.join(map(str,r['center'])),r['height_m'] or '—',
                     method,'已修改' if key in original else ''))
    ttk.Label(pane,text='选择轮廓，填写米数与来源。保存后重新生成和实走，旧存档保持不变。').grid(
        row=1,column=0,columnspan=5,sticky='w',pady=10)
    height, kind, reference = StringVar(win), StringVar(win,'估算'), StringVar(win)
    ttk.Entry(pane,width=10,textvariable=height).grid(row=2,column=0)
    ttk.Combobox(pane,width=14,state='readonly',values=list(KINDS),textvariable=kind).grid(row=2,column=1)
    ttk.Entry(pane,width=30,textvariable=reference).grid(row=2,column=2,padx=10,sticky='ew')

    def load_row(*_):
        if table.selection():
            key = table.selection()[0]
            item = original.get(key,{})
            height.set(item.get('height_m',by_id[key]['height_m'] or ''))
            reference.set(item.get('reference',''))
            kind.set(next((k for k,v in KINDS.items() if v == item.get('kind')),'估算'))

    def save(clear=False):
        try:
            if not table.selection():
                raise ValueError('请先选择建筑')
            item = by_id[table.selection()[0]]
            if item['method'] == 'reserved':
                raise ValueError('地标由精修层负责，不能覆盖')
            override(path,item,None if clear else height.get(),KINDS[kind.get()],reference.get(),original)
        except (ValueError,OSError) as error:
            messagebox.showerror('高度校正',str(error),parent=win)
            return
        win.destroy()
        app.review = app.photo = app.output = None
        app.checks = [False]*3
        app.controls()
        app.redraw()
        app.build()

    table.bind('<<TreeviewSelect>>',load_row)
    detail = StringVar(win)
    def explain(*_):
        if table.selection():
            row = by_id[table.selection()[0]]
            reference = row.get('evidence',{}).get('reference','')
            confidence = {'low':'低','medium':'中','high':'高',None:'预留'}[row['confidence']]
            reason = plot_map.REASONS.get(row.get('context_status'),'')
            detail.set(f'可信度 {confidence}　{reference or reason}')
    table.bind('<<TreeviewSelect>>',explain,add='+')
    ttk.Label(pane,textvariable=detail,wraplength=620).grid(row=4,column=0,columnspan=5,sticky='w')
    ttk.Button(pane,text='恢复原值',command=lambda: save(True)).grid(row=2,column=3)
    ttk.Button(pane,text='保存并重建',command=save).grid(row=2,column=4)
    ttk.Button(pane,text='查看底图与来源文件',command=lambda:os.startfile(review.data)).grid(
        row=3,column=0,columnspan=3,pady=(10,0),sticky='w')
    plot_map.attach(pane,table,by_id,review.data/'final.png')
    win.grab_set()
