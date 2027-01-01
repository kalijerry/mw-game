"""直接运行桌面工坊，或用 --check 在隐藏窗口核对安装。"""
from pathlib import Path
import json
import sys
import tkinter as tk
from tkinter import messagebox
import traceback


def main():
    root = tk.Tk()
    root.withdraw()
    check = len(sys.argv) in (3,4) and sys.argv[1] == '--check'
    try:
        from tools.real_district.studio.app import Studio
        from tools.real_district.studio.settings import bridge_path
        from tools.real_district.production import catalog
        app = Studio(root)
        if check:
            paths = {}
            for slug in app.sites:
                spec = catalog.load(slug)
                paths[slug] = catalog.recipe(slug,spec)
            if not bridge_path().is_file():
                raise ValueError('未找到原生建档工具')
            app.place.current(len(app.sites))
            app.select()
            root.update_idletasks()
            assert not app.slug and str(app.publish['state']) == 'disabled'
            report = dict(sites=paths,bridge=str(bridge_path()))
            if len(sys.argv) == 4:
                from tools.real_district.studio import workflow, settings
                index = app.codes.index(sys.argv[3])
                app.place.current(index)
                app.select()
                plan = settings.project(app.config,app.slug,False,[])
                review = workflow.generate(plan,app.status)
                app.ready(review)
                app.controls()
                for i in range(3):
                    app.show(i)
                    app.paint()
                report.update(evidence=str(review.evidence),token=review.token)
            with Path(sys.argv[2]).open('x',encoding='utf-8') as output:
                json.dump(report,output,indent=2)
            root.destroy()
            return 0
        root.deiconify()
        root.mainloop()
        return 0
    except Exception:
        error = traceback.format_exc()
        if check:
            with Path(sys.argv[2]+'.log').open('a',encoding='utf-8') as log:
                log.write(error)
        else:
            messagebox.showerror('街区工坊无法启动',error,parent=root)
        return 1


if __name__ == '__main__':
    sys.exit(main())
