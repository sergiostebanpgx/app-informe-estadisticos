# -*- mode: python ; coding: utf-8 -*-


a = Analysis(
    ['C:\\sergiostebanpgx\\informe-estadisticos\\scripts\\..\\scripts\\lanzador.py'],
    pathex=['C:\\sergiostebanpgx\\informe-estadisticos\\scripts\\..'],
    binaries=[],
    datas=[('C:\\sergiostebanpgx\\informe-estadisticos\\scripts\\..\\app\\web\\static', 'app\\web\\static'), ('C:\\sergiostebanpgx\\informe-estadisticos\\scripts\\..\\app\\excel\\motor.ps1', 'app\\excel')],
    hiddenimports=[],
    hookspath=[],
    hooksconfig={},
    runtime_hooks=[],
    excludes=[],
    noarchive=False,
    optimize=0,
)
pyz = PYZ(a.pure)

exe = EXE(
    pyz,
    a.scripts,
    a.binaries,
    a.datas,
    [],
    name='EstadisticoF-COL-31',
    debug=False,
    bootloader_ignore_signals=False,
    strip=False,
    upx=True,
    upx_exclude=[],
    runtime_tmpdir=None,
    console=True,
    disable_windowed_traceback=False,
    argv_emulation=False,
    target_arch=None,
    codesign_identity=None,
    entitlements_file=None,
)
