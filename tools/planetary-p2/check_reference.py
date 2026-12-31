"""Comparer la même sélection (100 %) au banc P0, sans accentuation."""
import json
from pathlib import Path
import cv2 as cv
import numpy as np

P0 = Path("target/diagnostics/planetary-p0")
P2 = P0.with_name("planetary-p2")


def check(case):
    folder = P2/case
    a = json.loads((folder/"analysis.json").read_text())
    root = P0/"corpus"/(case+"-01-reference")
    x, y, w, h = json.loads((root/"report.json").read_text())["common_xywh"]
    ref = cv.imread(str(root/"translated.tif"), -1)
    assert ref.shape == (h, w, 3)
    img = np.fromfile(folder/"100-global-mean.f32", "<f4").reshape(3,a["height"],a["width"])[::-1].transpose(1,2,0)
    # Partir du déplacement de la référence P2, puis ajuster la translation entre les deux empilements.
    shift = a["ranked"][0]["shift"]
    matrix = np.float32([[1,0,x+shift["dx"]],[0,1,y+shift["dy"]]])
    gray = lambda bgr: cv.cvtColor(bgr,cv.COLOR_BGR2GRAY)
    quality, matrix = cv.findTransformECC(gray(ref),gray(img),matrix,cv.MOTION_TRANSLATION,
                                          (cv.TERM_CRITERIA_COUNT | cv.TERM_CRITERIA_EPS,60,1e-6))
    assert quality > .98 and np.max(np.abs(matrix[:,2]-[x+shift["dx"],y+shift["dy"]]))<3
    aligned = cv.warpAffine(img,matrix,(w,h),flags=cv.INTER_LINEAR | cv.WARP_INVERSE_MAP)
    grey = gray(ref)
    globe = grey > .3*grey.max()
    rgb = ((aligned[globe].mean(axis=0,dtype=float)/ref[globe].mean(axis=0,dtype=float)-1)*100)[::-1]
    roi = json.loads((P0/"bench"/case/"selection.json").read_text())["control_xywh"]
    def contrast(frame,dx,dy):
        x,y,w,h = roi
        patch = gray(frame)[y+dy:y+dy+h,x+dx:x+dx+w]
        gx,gy = np.gradient(cv.GaussianBlur(patch,(0,0),1.5))
        return float(np.sqrt(np.mean(gx*gx+gy*gy))/patch.mean())
    # Ne pas interpoler les pixels pour les mesures de contraste.
    measures = dict(correlation=quality, rgb_delta_percent=rgb.tolist(),
                    control_p0=contrast(ref,0,0), control_p2=contrast(img,*map(round,matrix[:,2])))
    print(case, measures)
    (folder/"reference.json").write_text(json.dumps(measures,indent=2)+"\n")
    # Même rendu et même échelle, avec le fond autour du globe et des anneaux.
    rows,cols = np.where(globe)
    region = np.s_[max(0,rows.min()-25):rows.max()+26,max(0,cols.min()-25):cols.max()+26]
    return np.hstack([ref[region],aligned[region]])


if __name__ == "__main__":
    cv.setNumThreads(1)
    rows = [check(case) for case in ("JUP","SAT","MARS")]
    width = max(r.shape[1] for r in rows)
    view = np.vstack([np.pad(r,((0,0),((width-r.shape[1])//2,(width-r.shape[1])//2),(0,0))) for r in rows])
    assert cv.imwrite(str(P2/"reference.png"),np.rint(np.clip(view,0,1)*255).astype("uint8"))
