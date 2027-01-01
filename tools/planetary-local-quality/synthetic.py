"""Positive control with known truth, alternating local seeing, independent noise."""
import argparse
from pathlib import Path
import struct
import cv2 as cv
import numpy as np


def create(folder):
    folder.mkdir(parents=True, exist_ok=True)
    rng = np.random.default_rng(20270101)
    w = h = 192
    n = 160
    yy, xx = np.mgrid[:h, :w]
    r = np.hypot(xx-96, yy-96)
    envelope = np.clip((68-r)/5, 0, 1)
    texture = (0.32 + 0.065*np.sin(xx*0.68)*np.cos(yy*0.51)
               + 0.045*np.sin(yy*0.23) + 0.03*np.sin(xx*0.16+yy*0.31))
    truth = 0.015 + envelope*texture
    blurred = cv.GaussianBlur(truth, (0, 0), 2.2)
    left = 0.5-0.5*np.tanh((xx-96)/8)
    path = folder / "synthetic.ser"
    # SER monochrome, little-endian 16 bit. No timestamps, zero UTC header.
    header = b"LUCAM-RECORDER" + struct.pack("<7I",0,0,0,w,h,16,n) + bytes(40*3+16)
    assert len(header) == 178
    with path.open("wb") as stream:
        stream.write(header)
        for i in range(n):
            # Four-frame cadence gives BOTH independent parities both seeing states.
            sharp_mask = left if (i//2)%2 == 0 else 1-left
            data = sharp_mask*truth + (1-sharp_mask)*blurred + rng.normal(0,0.004,(h,w))
            stream.write(np.rint(np.clip(data,0,1)*65535).astype("<u2").tobytes())
    np.save(folder / "synthetic-truth.npy",truth)
    return path


if __name__ == "__main__":
    p = argparse.ArgumentParser(); p.add_argument("folder",type=Path)
    print(create(p.parse_args().folder))
