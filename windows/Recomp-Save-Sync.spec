# -*- mode: python ; coding: utf-8 -*-
"""PyInstaller spec — Recomp Save Sync (Windows, --onefile --windowed).

Gerar no PC do Harley (não dá para compilar um .exe Windows nesta VM Linux):
    pip install pyinstaller
    pyinstaller Recomp-Save-Sync.spec
O .exe fica em dist/Recomp-Save-Sync.exe.
Ou rode build-installer.bat, que faz tudo (PyInstaller + Inno Setup).

Notas:
- --onefile --windowed: um só .exe, sem janela de consola.
- O app usa APP_DIR = pasta do .exe quando empacotado (ver app.py,
  _app_dir()) só como pasta de instalação (só de leitura). Os dados
  graváveis (config.json, store/, save-backups/) vivem em
  %APPDATA%\\Recomp Save Sync (ver recomp_sync/paths.py, 1.0.1),
  nunca ao lado do .exe — Program Files não é gravável por um
  utilizador normal.
- O pacote recomp_sync é incluído explicitamente (hiddenimports) para o
  PyInstaller não deixar nenhum módulo de fora (inclui paths.py).
- Não há dados a embutir (datas vazio): config.json de exemplo e README
  vão junto no instalador Inno Setup, não dentro do .exe. Exceção: a
  base de recomps (recomp_sync/recomps.json) vai dentro do .exe, porque
  a janela "Base de recomps" lê-na em tempo de execução.
"""

block_cipher = None

a = Analysis(
    ["app.py"],
    pathex=["."],
    binaries=[],
    datas=[("recomp_sync/recomps.json", "recomp_sync")],
    hiddenimports=[
        "recomp_sync",
        "recomp_sync.autostart",
        "recomp_sync.daily",
        "recomp_sync.discovery",
        "recomp_sync.initial",
        "recomp_sync.paths",
        "recomp_sync.profiles",
        "recomp_sync.reconciler",
        "recomp_sync.server",
        "recomp_sync.single_instance",
        "recomp_sync.sync_core",
        "recomp_sync.tray",
        "recomp_sync.watcher",
        "pystray",
        "PIL",
        "PIL.Image",
        "PIL.ImageDraw",
        "PIL.ImageTk",
        "recomp_sync.card_cover",
        "recomp_sync.covers",
        "recomp_sync.support_section",
    ],
    hookspath=[],
    hooksconfig={},
    runtime_hooks=[],
    excludes=[],
    win_no_prefer_redirects=False,
    win_private_assemblies=False,
    cipher=block_cipher,
    noarchive=False,
)

pyz = PYZ(a.pure, a.zipped_data, cipher=block_cipher)

exe = EXE(
    pyz,
    a.scripts,
    a.binaries,
    a.zipfiles,
    a.datas,
    [],
    name="Recomp-Save-Sync",
    debug=False,
    bootloader_ignore_signals=False,
    strip=False,
    upx=True,
    upx_exclude=[],
    runtime_tmpdir=None,
    console=False,
    disable_windowed_traceback=False,
    argv_emulation=False,
    target_arch=None,
    codesign_identity=None,
    entitlements_file=None,
    icon=None,
)
