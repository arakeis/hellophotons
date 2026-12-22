"""Champ de contrôle indépendant : PSF connue variant dans le champ et entre RVB."""
from pathlib import Path
import sys
import numpy as np
rng=np.random.default_rng(40817)
size=1120
image=np.full((3,size,size),.03)
coordinates=[]
yy,xx=np.mgrid[-22:23,-22:23]
for y in range(65,size-40,120):
 for x in range(65,size-40,120):
  dx,dy=rng.uniform(-.45,.45,2);flux=rng.uniform(14,32);theta=1.2*x/size
  sx=2.1+1.6*x/size;sy=2.8-.6*x/size;cs=np.cos(theta);sn=np.sin(theta)
  for c in range(3):
   shiftx=(c-1)*.6*(x/size-.5);shifty=(c-1)*.5*(y/size-.5)
   u=xx-dx-shiftx;v=yy-dy-shifty
   def profile(u,v):return np.exp(-.5*((cs*u+sn*v)**2/sx**2+(-sn*u+cs*v)**2/sy**2))
   psf=.91*profile(u,v)+.09*profile(u-1.6*x/size,v-.8*y/size)
   psf/=psf.sum()
   image[c,y-22:y+23,x-22:x+23]+=flux*(1+.1*(c-1))*psf
  coordinates.append([x+dx,y+dy,sx,sy,theta])
image+=rng.normal(0,.0025,image.shape)
path=Path(sys.argv[1]);path.parent.mkdir(parents=True,exist_ok=True)
cards=["SIMPLE  =                    T","BITPIX  =                  -32","NAXIS   =                    3",f"NAXIS1  = {size:20d}",f"NAXIS2  = {size:20d}","NAXIS3  =                    3","END"]
header=''.join(c.ljust(80)for c in cards).encode();header+=b' '*((-len(header))%2880)
pixels=image.astype('>f4').tobytes();pixels+=b'\0'*((-len(pixels))%2880)
path.write_bytes(header+pixels)
np.savez_compressed(path.with_suffix('.truth.npz'),stars=coordinates)
print(len(coordinates),'étoiles synthétiques',path)
