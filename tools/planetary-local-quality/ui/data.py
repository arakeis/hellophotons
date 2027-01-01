"""Prepare genuine zone selections and original-frame crops for the UI mockup."""
import base64
from functools import lru_cache
import json
from pathlib import Path
import sys

import cv2 as cv
import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from compare import load, display, png, grey
from geometry import zones


def build(root, p0):
    result = {}
    for sub, label in [(".", "40 / 32"), ("sparse", "40 / 48"), ("wide", "64 / 48"), ("mixed", "40 + 80"), ("auto", "Automatique")]:
        captures = {}
        for case, source in [("JUP", "jupiter-robin-1200.ser"), ("SAT", "corpus/saturn-borodog-1200.ser"), ("MARS", "corpus/mars-borodog-1200.ser")]:
            folder = root / sub / case
            a = json.loads((folder / "analysis.json").read_text())
            r = json.loads((folder / "all.json").read_text())["report"]
            meta = json.loads((folder / "metrics.json").read_text())
            base, final = load(folder, "current-global", a), load(folder, "all-both", a)
            h, w = base.shape[:2]
            origin = a["ranked"][0]
            d = origin["disk"]
            half = min(int(d["previewHalf"])+20,int(d["x"]),int(d["y"]),w-int(d["x"]),h-int(d["y"]))
            if r.get('automatic') is not None and r['zones']:
                extent = max(max(abs(z['x']-round(d['x']))+z['size']//2, abs(z['y']-round(d['y']))+z['size']//2) for z in zones(r))
                half = min(max(half, int(extent)+8),int(d['x']),int(d['y']),w-int(d['x']),h-int(d['y']))
            left, top = round(d["x"])-half, round(d["y"])-half
            crop = np.s_[top:top+2*half, left:left+2*half]
            scale = 0.9 / np.nanpercentile(base[crop],99.5)
            layers = r.get("layers", [{"step":r["settings"]["step"], "radius":r["settings"]["radius"],
                      "cols":r["cols"],"rows":r["rows"],"offset":0}])
            raw = np.memmap(p0 / source, "uint8", "r", offset=178, shape=(a["count"],h,w))
            measurements = {m["index"]:m for m in a["ranked"]}
            @lru_cache(maxsize=12)
            def rgb(index):
                return cv.cvtColor(raw[index].astype("uint16")*4,cv.COLOR_BayerRGGB2RGB).astype("f")/1020
            def original(index, x, y, radius):
                m = measurements[index]
                yy,xx=np.mgrid[y-radius:y+radius,x-radius:x+radius].astype("f")
                xx += m["shift"]["dx"]-origin["shift"]["dx"]
                yy += m["shift"]["dy"]-origin["shift"]["dy"]
                image=cv.remap(rgb(index),xx,yy,cv.INTER_LINEAR)
                return png(display(image,scale))
            nodes = []
            global_set = set(r["global_selected"])
            sizes = [group['size'] for group in meta['run']['layers']]
            for z in zones(r):
                idx = z['index']
                x, y = z['x'], z['y']
                radius = z['size']//2
                li = sizes.index(z['size'])
                chosen = r['local_selected'][idx]
                chosen_set = set(chosen)
                new = [j for j in chosen if j not in global_set]
                removed = [j for j in r['global_selected'] if j not in chosen_set]
                keep = new[0] if new else chosen[0]
                reject = removed[0] if removed else next(j for j in r['indices'] if j not in chosen_set)
                window = np.s_[y-radius:y+radius,x-radius:x+radius]
                nodes.append({'id':idx,'number':len(nodes)+1,'layer':li,'x':x-left,'y':y-top,'size':2*radius,
                    'indices':sorted(chosen),'changed':len(new),'keepIndex':keep+1,'rejectIndex':reject+1,
                    'keep':original(keep,x,y,radius),'reject':original(reject,x,y,radius),
                    'before':png(display(base[window],scale)),'after':png(display(final[window],scale))})
            captures[case]={"name":{"JUP":"Jupiter","SAT":"Saturne","MARS":"Mars"}[case],"width":2*half,"height":2*half,
                "before":png(display(base[crop],scale)),"after":png(display(final[crop],scale)),"nodes":nodes,
                "frames":a["count"],"kept":r["selected_per_node"],"global":sorted(global_set),"layers":meta["run"]["layers"],"automatic":r.get("automatic")}
            rgb.cache_clear()
        result[sub]={"label":label,"captures":captures}
    return result


if __name__ == "__main__":
    root=Path(sys.argv[1]);p0=Path(sys.argv[2])
    data=build(root,p0)
    (root/'ui-data.json').write_text(json.dumps(data,ensure_ascii=False))
