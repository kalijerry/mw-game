"""制作目录、客户端和单人存档的本地偏好。"""
import json
import os
from pathlib import Path
import sys
from tempfile import NamedTemporaryFile
from tkinter import Toplevel, StringVar, filedialog, messagebox, ttk

from .workflow import Project


def application():
    return Path(sys.executable).parent if getattr(sys, 'frozen', False) else Path.cwd()


def preferences():
    from ..importer import default_save_dir
    here = application()
    root = Path(os.environ.get('LOCALAPPDATA', str(Path.home()))) / 'mw-districts'
    game = here.parent/'mw-nightly-windows-x64'/'mw-game.exe'
    options = dict(root=str(root), game=str(game), save=str(default_save_dir(game)))
    config = here/'settings.json'
    if config.is_file():
        values = json.loads(config.read_text('utf-8-sig'))
        options.update({k:values[k] for k in options if isinstance(values.get(k),str)})
    return options


def bridge_path():
    if getattr(sys, 'frozen', False):
        return Path(sys._MEIPASS)/'district.exe'
    return Path(os.environ.get('CARGO_TARGET_DIR','client/target'))/'debug/examples/district.exe'


def path(value):
    result = Path(value.strip()).expanduser()
    if not value.strip() or not result.is_absolute():
        raise ValueError('请在设置中选择完整的绝对路径')
    return result


def project(config, slug, online, values):
    root, game = path(config['root']), path(config['game'])
    if root.is_relative_to(path(config['save'])):
        raise ValueError('请把制作目录放在游戏存档目录之外')
    options = (root,game,bridge_path().resolve(),slug,online)
    if slug:
        return Project(*options)
    name, lat, lon = values
    try:
        center = float(lat),float(lon)
    except ValueError as error:
        raise ValueError('纬度和经度都需要填写十进制数字') from error
    return Project(*options,center,name)


def edit(owner, config, changed):
    top = Toplevel(owner)
    top.title('本机路径')
    top.transient(owner)
    top.resizable(False,False)
    box = ttk.Frame(top,padding=22)
    box.pack()
    fields = {k:StringVar(top,v) for k,v in config.items()}

    def pick(key):
        if key == 'game':
            value = filedialog.askopenfilename(parent=top,title='选择游戏客户端',filetypes=[('程序','*.exe')])
        else:
            value = filedialog.askdirectory(parent=top,title='选择目录')
        if value:
            fields[key].set(value)

    for i,(key,label) in enumerate((('game','游戏客户端'),('root','制作缓存'),('save','游戏存档根目录'))):
        ttk.Label(box,text=label).grid(row=i,column=0,sticky='w')
        ttk.Entry(box,textvariable=fields[key],width=56).grid(row=i,column=1,padx=12,pady=8)
        ttk.Button(box,text='选择',command=lambda k=key: pick(k)).grid(row=i,column=2)
    ttk.Label(box,text='选择包含 worlds 的上一级目录。切换目录后需重新生成或读取缓存。').grid(
        row=3,column=0,columnspan=3,sticky='w',pady=12)

    def apply():
        try:
            values = {k:str(path(v.get())) for k,v in fields.items()}
            if Path(values['save']).name.lower() == 'worlds':
                raise ValueError('请选择 worlds 的上一级目录')
            if not Path(values['game']).is_file():
                raise ValueError('找不到游戏客户端')
            with NamedTemporaryFile('w', encoding='utf-8', dir=application(), delete=False) as out:
                json.dump(values,out,ensure_ascii=False,indent=2)
            Path(out.name).replace(application()/'settings.json')
        except (OSError, ValueError) as exc:
            messagebox.showerror('无法保存配置',str(exc),parent=top)
            return
        config.update(values)
        top.destroy()
        changed()
    ttk.Button(box,text='保存',command=apply).grid(row=4,column=2)
    top.grab_set()
