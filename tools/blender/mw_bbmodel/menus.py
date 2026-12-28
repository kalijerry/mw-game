"""菜单项。"""
import bpy
from bpy_extras.io_utils import ExportHelper, ImportHelper

from . import reader, writer


def tell(operator, notes):
    for note in notes:
        operator.report({"WARNING"}, note)
    if not notes:
        return

    def draw(menu, _):
        for note in notes[:15]:
            menu.layout.label(text=note)
        if len(notes) > 15:
            menu.layout.label(text=f"还有 {len(notes) - 15} 条，见信息编辑器")

    if not bpy.app.background:
        bpy.context.window_manager.popup_menu(draw, title="已保存，但有需要看的地方", icon="ERROR")


class ImportModel(bpy.types.Operator, ImportHelper):
    """打开建模原件"""
    bl_idname = "import_scene.mw_bbmodel"
    bl_label = "导入建模原件"
    bl_options = {"UNDO"}
    filename_ext = ".bbmodel"
    filter_glob: bpy.props.StringProperty(default="*.bbmodel", options={"HIDDEN"})
    merge: bpy.props.EnumProperty(name="零件", default="AUTO", items=(
        ("AUTO", "自动", "零件很多时每组并成一个物体"), ("MERGE", "并起来", "更流畅"), ("SPLIT", "分开", "一个零件一个物体")))

    def execute(self, context):
        try:
            reader.load(self.filepath, {"AUTO": None, "MERGE": True, "SPLIT": False}[self.merge])
        except (ValueError, KeyError, IndexError, OSError) as error:
            self.report({"ERROR"}, f"打不开：{error}")
            return {"CANCELLED"}
        return {"FINISHED"}


class ExportModel(bpy.types.Operator, ExportHelper):
    """保存成建模原件"""
    bl_idname = "export_scene.mw_bbmodel"
    bl_label = "导出建模原件"
    filename_ext = ".bbmodel"
    filter_glob: bpy.props.StringProperty(default="*.bbmodel", options={"HIDDEN"})

    def invoke(self, context, event):
        try:
            collection, _ = writer.chosen()
        except ValueError:
            collection = None
        if collection and not self.filepath:
            self.filepath = collection.get("mw_path", collection.name + self.filename_ext)
        return ExportHelper.invoke(self, context, event)

    def execute(self, context):
        try:
            notes = writer.save(self.filepath)
        except (ValueError, OSError) as error:
            self.report({"ERROR"}, f"没保存：{error}")
            return {"CANCELLED"}
        tell(self, notes)
        return {"FINISHED"}


def import_entry(menu, context):
    menu.layout.operator(ImportModel.bl_idname, text="建模原件 (.bbmodel)")


def export_entry(menu, context):
    menu.layout.operator(ExportModel.bl_idname, text="建模原件 (.bbmodel)")


def register():
    bpy.utils.register_class(ImportModel)
    bpy.utils.register_class(ExportModel)
    bpy.types.TOPBAR_MT_file_import.append(import_entry)
    bpy.types.TOPBAR_MT_file_export.append(export_entry)


def unregister():
    bpy.types.TOPBAR_MT_file_export.remove(export_entry)
    bpy.types.TOPBAR_MT_file_import.remove(import_entry)
    bpy.utils.unregister_class(ExportModel)
    bpy.utils.unregister_class(ImportModel)
