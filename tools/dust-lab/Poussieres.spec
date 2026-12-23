# Construction locale par PyInstaller, en dossier pour conserver les bibliothèques séparées.
from pathlib import Path
import sys
import subprocess
from PySide6.QtGui import QImage, QPainter
from PySide6.QtSvg import QSvgRenderer

root = Path(SPECPATH)
editor = "--editor" in sys.argv
icns = None
if sys.platform == "darwin":
    cache = Path(workpath)
    icons = cache / "Poussieres.iconset"
    icons.mkdir(exist_ok=True, parents=True)
    svg = QSvgRenderer(str(root / "app-icon.svg"))
    for n in (16,32,128,256,512):
        for factor in (1,2):
            image = QImage(n * factor, n * factor, QImage.Format_ARGB32_Premultiplied)
            image.fill(0)
            painter = QPainter(image)
            svg.render(painter)
            painter.end()
            suffix = "@2x" if factor == 2 else ""
            image.save(str(icons / f"icon_{n}x{n}{suffix}.png"))
    icns = str(cache / "Poussieres.icns")
    subprocess.run(["iconutil","-c","icns",str(icons),"-o",icns],check=True)
inputs = Analysis([str(root/("editor.py" if editor else "desktop.py"))], pathex=[str(root)],
    datas=[(str(root / name), ".") for name in ("dust-v0.npz","context-v2.npz")],
    excludes=["matplotlib","IPython","pytest","tkinter","PySide6.QtQml","PySide6.QtQuick"])
pyz = PYZ(inputs.pure)
engine = EXE(pyz, inputs.scripts, [], exclude_binaries=True, name="Poussieres", console=False,
             upx=False,argv_emulation=False)
dist = COLLECT(engine, inputs.binaries, inputs.datas, name="Poussieres", upx=False)
if sys.platform == "darwin":
    app = BUNDLE(dist, name="Poussieres.app", icon=icns, bundle_identifier="fr.hellophotons.dust.editor" if editor else "fr.hellophotons.dust",
        info_plist={
            "CFBundleDisplayName":"Poussières",
            "CFBundleVersion":"4.1.0",
            "CFBundleShortVersionString":"4.1",
            "CFBundleDevelopmentRegion":"fr",
            "CFBundleLocalizations":["fr"],
            "NSHighResolutionCapable":True,
            "CFBundleDocumentTypes":[] if editor else [{
                "CFBundleTypeName":"FITS", "CFBundleTypeRole":"Viewer",
                "CFBundleTypeExtensions":["fits","fit","fts"], "LSHandlerRank":"Alternate"
            }, {
                "CFBundleTypeName":"XISF", "CFBundleTypeRole":"Viewer",
                "CFBundleTypeExtensions":["xisf"], "LSHandlerRank":"Alternate"
            }],
        })
