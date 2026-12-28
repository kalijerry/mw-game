"""建模原件（`.bbmodel`）的 Blender 导入导出插件。说明见上一层的 README.md。"""
bl_info = {
    "name": "mw-game 建模原件 (.bbmodel)",
    "author": "mw-game",
    "version": (1, 0, 0),
    "blender": (5, 0, 0),
    "location": "文件 > 导入 / 导出",
    "description": "直接打开和保存仓库 art/ 里的 .bbmodel",
    "category": "Import-Export",
}

try:
    import bpy
except ImportError:  # 换算部分不需要 Blender，单元测试直接用
    bpy = None

if bpy:
    from .menus import register, unregister
