# Construction locale par PyInstaller, en dossier pour conserver les bibliothèques séparées.
from pathlib import Path
from runpy import run_path
import sys
import subprocess
from PySide6.QtCore import QLibraryInfo
from PySide6.QtGui import QImage, QPainter
from PySide6.QtSvg import QSvgRenderer

root = Path(SPECPATH)
# Même bibliothèque locale pour l’application autonome et l’éditeur intégré.
native = run_path(str(root / "dust_native.py"))["library_path"]()
subprocess.run(["cargo", "build", "--locked", "--release", "-p", "hp-dust",
                "--target-dir", str(native.parent.parent)], cwd=root, check=True)
branding = run_path(str(root / "branding.py"))
name = branding["NAME"]
version = branding["VERSION"]
editor = "--editor" in sys.argv
icns = None
if sys.platform == "darwin":
    cache = Path(workpath)
    icons = cache / f"{name}.iconset"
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
    icns = str(cache / f"{name}.icns")
    subprocess.run(["iconutil","-c","icns",str(icons),"-o",icns],check=True)
catalog_root = root.parents[1] / "app" / "src" / "i18n"
translations = Path(QLibraryInfo.path(QLibraryInfo.TranslationsPath))
resources = [
    (str(catalog_root / lang / f"{domain}.json"), f"i18n/{lang}")
    for lang in ("fr", "en")
    for domain in ("common", "settings", "dust")
]
# Qt Widgets fournit les textes anglais à la source. Embarquer la traduction française.
resources.append((str(translations / "qtbase_fr.qm"), "i18n/qt"))
if not editor:
    resources.append((str(root / "LIRE-MOI.txt"), "."))
inputs = Analysis([str(root/("editor.py" if editor else "desktop.py"))], pathex=[str(root)],
    binaries=[(str(native), ".")],
    datas=[(str(root / model), ".") for model in ("dust-v0.npz","context-v2.npz")] + resources,
    excludes=["matplotlib","IPython","pytest","tkinter","PySide6.QtQml","PySide6.QtQuick"])
pyz = PYZ(inputs.pure)
engine = EXE(pyz, inputs.scripts, [], exclude_binaries=True, name=name, console=False,
             upx=False,argv_emulation=False)
dist = COLLECT(engine, inputs.binaries, inputs.datas, name=name, upx=False)
if sys.platform == "darwin":
    app = BUNDLE(dist, name=f"{name}.app", icon=icns, bundle_identifier="fr.hellophotons.dust.editor" if editor else "fr.hellophotons.dust",
        info_plist={
            "CFBundleDisplayName":name,
            "CFBundleVersion":version + ".0",
            "CFBundleShortVersionString":version,
            "CFBundleDevelopmentRegion":"fr",
            "CFBundleLocalizations":["fr","en"],
            "NSHighResolutionCapable":True,
            "CFBundleDocumentTypes":[] if editor else [{
                "CFBundleTypeName":"FITS", "CFBundleTypeRole":"Viewer",
                "CFBundleTypeExtensions":["fits","fit","fts"], "LSHandlerRank":"Alternate"
            }, {
                "CFBundleTypeName":"XISF", "CFBundleTypeRole":"Viewer",
                "CFBundleTypeExtensions":["xisf"], "LSHandlerRank":"Alternate"
            }],
        })
