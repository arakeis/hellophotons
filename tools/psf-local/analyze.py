#!/usr/bin/env python3
"""Analyse PSF expérimentale : apprentissage multi-étoiles et prédiction réservée.
Implémentation indépendante, à partir de méthodes publiques. Aucune correction
n'est appliquée à l'image. Voir README.md pour le protocole et ses limites.
"""
import argparse
import hashlib
import json
from pathlib import Path
import sys
import numpy as np
import scipy
from scipy.ndimage import gaussian_filter, maximum_filter, map_coordinates, spline_filter, minimum_filter
from scipy.optimize import least_squares

RADIUS = 20
YY, XX = np.mgrid[-RADIUS:RADIUS+1, -RADIUS:RADIUS+1]
RR = XX*XX+YY*YY
CORE = RR <= 8**2
EVALUATE = RR <= 14**2
RING = (RR >= 16**2) & (RR <= 20**2)

def read_fits(path):
    """HDU primaire FITS flottant, mono/RVB ; autres formats refusés explicitement."""
    header = {}
    with open(path, 'rb') as f:
        ended = False
        while not ended:
            block = f.read(2880)
            if len(block) != 2880:
                raise ValueError('En-tête FITS incomplet')
            for i in range(0, 2880, 80):
                card = block[i:i+80].decode('ascii')
                key = card[:8].strip()
                if key == 'END':
                    ended = True
                    break
                if card[8:10] == '= ':
                    header[key] = card[10:].split('/')[0].strip().strip("'")
        if int(header.get('BITPIX', '0')) not in (-32, -64):
            raise ValueError('Cet outil accepte les FITS flottants -32/-64 uniquement')
        axes = [int(header[f'NAXIS{i}']) for i in range(1, int(header['NAXIS'])+1)]
        if len(axes) not in (2, 3) or (len(axes) == 3 and axes[2] not in (1, 3)):
            raise ValueError('Image primaire mono ou RVB requise')
        dtype = '>f4' if int(header['BITPIX']) == -32 else '>f8'
        data = np.fromfile(f, dtype=dtype, count=int(np.prod(axes)))
        if data.size != int(np.prod(axes)):
            raise ValueError('Pixels FITS incomplets')
    data = data.reshape(tuple(reversed(axes))).astype(float)
    if data.ndim == 2:
        data = data[None]
    return data*float(header.get('BSCALE', 1))+float(header.get('BZERO', 0))

def plane_background(image):
    valid = np.isfinite(image) & (image > 0) & (image < .995)
    mask = valid & RING
    design = np.stack([np.ones_like(XX), XX, YY], axis=-1)
    if mask.sum() < 150:
        raise ValueError('couronne invalide')
    for _ in range(4):
        coefficients = np.linalg.lstsq(design[mask], image[mask], rcond=None)[0]
        residual = image - design@coefficients
        center = np.median(residual[mask])
        noise = max(1e-7, 1.4826*np.median(abs(residual[mask]-center)))
        mask = valid & RING & (abs(residual-center) < 3.5*noise)
    return image-design@coefficients, noise, valid

def fit_green(stamp):
    signal, noise, valid = plane_background(stamp)
    mask = valid & (RR <= 12**2)
    weights = np.maximum(signal, 0)*(RR <= 7**2)
    x0 = (weights*XX).sum()/weights.sum()
    y0 = (weights*YY).sum()/weights.sum()
    peak = float(np.max(signal[CORE & valid]))
    def model(p):
        amp, x, y, sx, sy, rho, bg = p
        a = (XX-x)/sx
        b = (YY-y)/sy
        return bg + amp*np.exp(-.5*(a*a+b*b-2*rho*a*b)/(1-rho*rho))
    fit = least_squares(lambda p: ((model(p)-signal)/noise)[mask],
                        [peak, x0, y0, 3, 3, 0, 0],
                        bounds=([0, -5, -5, .6, .6, -.75, -.03],
                                [2, 5, 5, 8, 8, .75, .03]),
                        loss='soft_l1', max_nfev=100)
    amp, x, y, sx, sy, rho, _ = fit.x
    covariance = np.array([[sx*sx, rho*sx*sy], [rho*sx*sy, sy*sy]])
    widths = 2.355*np.sqrt(np.linalg.eigvalsh(covariance))
    score = np.sqrt(np.mean(((model(fit.x)-signal)[mask]/noise)**2))
    return dict(dx=float(x), dy=float(y), covariance=covariance,
                snr=peak/noise, rms=float(score), widths=widths,
                success=bool(fit.success))

def select_stars(data, targets):
    usable=np.isfinite(data)&(data>0)&(data<.995)
    coefficients=np.array([spline_filter(np.where(m,p,np.nanmedian(p[m])),order=3) for p,m in zip(data,usable)])
    trustworthy=np.array([minimum_filter(m.astype(np.uint8),size=5) for m in usable])
    ref = data[data.shape[0]//2]
    valid = np.isfinite(ref) & (ref > 0) & (ref < .995)
    fill = np.where(valid, ref, np.nanmedian(ref[valid]))
    smooth = gaussian_filter(fill, 1.2)
    contrast = smooth-gaussian_filter(fill, 16)
    differences = ref[:, 1:]-ref[:, :-1]
    noise = 1.0484*np.nanmedian(abs(differences[np.isfinite(differences)]))
    threshold = 6*noise/(np.sqrt(4*np.pi)*1.2)
    maxima = (contrast == maximum_filter(contrast, size=11)) & (contrast > threshold)
    maxima[:RADIUS+6] = maxima[-RADIUS-6:] = False
    maxima[:, :RADIUS+6] = maxima[:, -RADIUS-6:] = False
    ys, xs = np.nonzero(maxima)
    order = np.argsort(contrast[ys, xs])[::-1]
    positions = []
    for i in order:
        x, y = int(xs[i]), int(ys[i])
        if any((x-a)**2+(y-b)**2 < 38**2 for a, b in positions):
            continue
        positions.append((x, y))
        if len(positions)>=300:break
    for target in targets:
        if not any(np.hypot(x-target[0], y-target[1]) < 7 for x, y in positions):
            positions.append(tuple(target))
    accepted = []
    rejected = {}
    for index, (x, y) in enumerate(positions):
        try:
            cut = data[:, y-RADIUS:y+RADIUS+1, x-RADIUS:x+RADIUS+1]
            fit = fit_green(cut[len(cut)//2])
            if not fit['success'] or fit['snr'] < 8 or fit['rms'] > 1.6:
                raise ValueError('profil faible ou résidu excessif')
            if fit['widths'][0] < 2 or fit['widths'][1] > 14:
                raise ValueError('largeur hors domaine')
            if fit['widths'][0]/fit['widths'][1] < .55:
                raise ValueError('forme trop allongée')
            cx, cy = x+fit['dx'], y+fit['dy']
            coords = [cy+YY, cx+XX]
            stamps, noises = [], []
            for channel,mask in zip(coefficients,trustworthy):
                image = map_coordinates(channel, coords, order=3, mode='constant', cval=np.nan,prefilter=False)
                image=np.where(map_coordinates(mask,coords,order=0,mode='constant',cval=0,prefilter=False)>0,image,np.nan)
                signal, local_noise, valid = plane_background(image)
                flux = signal[(RR <= 12**2) & valid].sum()
                if flux < 20*local_noise*np.sqrt(np.sum((RR <= 12**2) & valid)):
                    raise ValueError('flux couleur mal contraint')
                normalized = np.where(valid, signal/flux, np.nan)
                stamps.append(normalized)
                noises.append(local_noise/flux)
            accepted.append(dict(x=float(cx), y=float(cy), fit=fit,
                                 stamps=np.asarray(stamps), noises=np.asarray(noises),
                                 target=any(np.hypot(cx-a, cy-b) < 8 for a, b in targets)))
        except (ValueError, FloatingPointError) as error:
            rejected[str(error)] = rejected.get(str(error), 0)+1
        if index % 50 == 0:
            print(f'Sélection {index+1}/{len(positions)}, {len(accepted)} retenues', flush=True)
    return accepted, rejected

def empirical(stars, point=None, count=16):
    positions = np.array([[s['x'], s['y']] for s in stars])
    distance = np.zeros(len(stars)) if point is None else np.linalg.norm(positions-point, axis=1)
    indices = np.arange(len(stars)) if point is None else np.argsort(distance)[:min(count, len(stars))]
    selected = [stars[i] for i in indices]
    distance = distance[indices]
    bandwidth = max(256., float(distance[-1]) if len(distance) else 256.)
    spatial = np.ones(len(selected)) if point is None else np.exp(-.5*(distance/bandwidth)**2)
    stamps = np.array([s['stamps'] for s in selected])
    noises = np.array([s['noises'] for s in selected])
    weights = 1/np.maximum(noises, 1e-9)**2
    weights = np.minimum(weights, np.quantile(weights, .75, axis=0))*spatial[:, None]
    center = np.nanmedian(stamps, axis=0)
    # Rejet de pixels contaminés, exprimé dans le bruit individuel de chaque étoile.
    keep = np.isfinite(stamps) & (abs(stamps-center) < 4*noises[:, :, None, None])
    numerator = np.nansum(np.where(keep, stamps, 0)*weights[:, :, None, None], axis=0)
    denominator = np.sum(keep*weights[:, :, None, None], axis=0)
    kernel = numerator/np.maximum(denominator, 1e-20)
    # Lissage faible du bruit résiduel ; bande finie clairement définie.
    kernel = np.array([gaussian_filter(k, .45) for k in kernel])
    taper = np.clip((16-np.sqrt(RR))/2, 0, 1)
    kernel = np.maximum(kernel, 0)*taper
    kernel /= kernel.sum(axis=(1, 2))[:, None, None]
    effective = weights.sum(axis=0)**2/(weights**2).sum(axis=0)
    return kernel, dict(neighbors=len(selected), effectiveStars=effective.tolist(),
                        radiusPx=float(distance.max(initial=0)))

def analytic(stars, circular=False):
    covariances = np.array([s['fit']['covariance'] for s in stars])
    covariance = np.median(covariances, axis=0)
    if circular:
        covariance = np.eye(2)*np.trace(covariance)/2
    inverse = np.linalg.inv(covariance)
    kernel = np.exp(-.5*(inverse[0, 0]*XX*XX+2*inverse[0, 1]*XX*YY+inverse[1, 1]*YY*YY))
    kernel /= kernel.sum()
    return np.repeat(kernel[None], stars[0]['stamps'].shape[0], axis=0)

def predict(star, kernel):
    channels = len(kernel)
    ref = channels//2
    coords = np.array([YY+RADIUS, XX+RADIUS], dtype=float)
    observed = star['stamps']
    def shifted(dx, dy):
        return np.array([map_coordinates(k, coords-np.array([dy, dx])[:, None, None],
                                         order=3, mode='constant', cval=0) for k in kernel])
    def residual(p):
        dx, dy, amp, bg = p
        return ((amp*shifted(dx, dy)[ref]+bg-observed[ref])/star['noises'][ref])[CORE & np.isfinite(observed[ref])]
    fit = least_squares(residual, [0, 0, 1, 0], bounds=([-2, -2, .5, -.01], [2, 2, 1.5, .01]),
                        loss='soft_l1', max_nfev=40)
    moved = shifted(*fit.x[:2])
    errors = []
    for c in range(channels):
        valid = np.isfinite(observed[c])
        core = CORE & valid
        design = np.stack([moved[c], np.ones_like(XX)], axis=-1)
        amp, bg = np.linalg.lstsq(design[core], observed[c][core], rcond=None)[0]
        predicted = amp*moved[c]+bg
        error = (predicted-observed[c])/star['noises'][c]
        errors.append(dict(rms=float(np.sqrt(np.mean(error[EVALUATE & valid]**2))),
                           coreRms=float(np.sqrt(np.mean(error[CORE & valid]**2))),
                           wingsRms=float(np.sqrt(np.mean(error[EVALUATE & ~CORE & valid]**2)))))
    return errors, moved

def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('input', type=Path)
    parser.add_argument('output', type=Path)
    parser.add_argument('--neighbors', type=int, default=16)
    parser.add_argument('--target',action='append',default=[],help='Étoile réservée au contrôle, coordonnées X,Y depuis zéro')
    args = parser.parse_args()
    args.output.mkdir(parents=True, exist_ok=False)
    data = read_fits(args.input)
    targets=[tuple(map(int,point.split(','))) for point in args.target]
    if args.neighbors<8:raise ValueError('Au moins huit voisines requises')
    if any(len(p)!=2 or not (RADIUS+6<=p[0]<data.shape[2]-RADIUS-6 and RADIUS+6<=p[1]<data.shape[1]-RADIUS-6) for p in targets):raise ValueError('Coordonnées de contrôle hors du domaine sûr')
    stars, rejected = select_stars(data, targets)
    stars.sort(key=lambda s: (s['y'], s['x']))
    train = [s for i, s in enumerate(stars) if i % 4 != 0 and not s['target']]
    test = [s for i, s in enumerate(stars) if i % 4 == 0 or s['target']]
    if len(train) < 16 or len(test) < 6:
        raise RuntimeError(f'Échantillon insuffisant : {len(train)} apprentissage, {len(test)} contrôle')
    models = dict(circular=analytic(train, True), elliptical=analytic(train), globalEmpirical=empirical(train)[0])
    rows = []
    for index, star in enumerate(test):
        local, support = empirical(train, [star['x'], star['y']], args.neighbors)
        row = dict(center=[star['x'], star['y']], target=star['target'], support=support, errors={})
        for name, kernel in {**models, 'localEmpirical': local}.items():
            row['errors'][name], _ = predict(star, kernel)
        rows.append(row)
        if star['target']:
            np.savez_compressed(args.output/f'target-{index}.npz', observed=star['stamps'], local=local,
                                globalEmpirical=models['globalEmpirical'])
        print(f'Prédiction {index+1}/{len(test)}', flush=True)
    summary = {}
    for name in [*models, 'localEmpirical']:
        scores = np.array([[r['errors'][name][c]['rms'] for c in range(data.shape[0])] for r in rows])
        summary[name] = dict(medianRmsByChannel=np.median(scores, axis=0).tolist(),
                             medianRms=float(np.median(scores)), p90Rms=float(np.quantile(scores, .9)))
    report = dict(source=str(args.input), sha256=hashlib.sha256(args.input.read_bytes()).hexdigest(),
                  numpy=np.__version__, scipy=scipy.__version__, training=len(train), heldout=len(test),
                  targetsHeldout=sum(s['target'] for s in test), rejected=rejected, summary=summary, stars=rows,
                  configuration=dict(neighbors=args.neighbors,targets=targets,patchSide=2*RADIUS+1,predictionRadius=14,kernelSupportRadius=16,maxCandidates=300),
                  trainingCenters=[[s['x'],s['y']]for s in train])
    rng=np.random.default_rng(20261221)
    boot=rng.integers(0,len(rows),(2000,len(rows)))
    report['pairedBootstrap']={}
    for baseline in ['circular','elliptical','globalEmpirical']:
        a=np.array([[r['errors'][baseline][c]['rms']for c in range(data.shape[0])]for r in rows])
        b=np.array([[r['errors']['localEmpirical'][c]['rms']for c in range(data.shape[0])]for r in rows])
        improvement=1-np.median(b[boot],axis=(1,2))/np.median(a[boot],axis=(1,2))
        report['pairedBootstrap'][baseline]=dict(improvement=float(1-np.median(b)/np.median(a)),interval95=np.quantile(improvement,[.025,.975]).tolist(),replicates=2000,unit='star')
    assert not(set(map(tuple,report['trainingCenters']))&set(tuple(r['center'])for r in rows))
    (args.output/'report.json').write_text(json.dumps(report, indent=2))
    print(json.dumps({k:v for k,v in report.items() if k!='stars'}, indent=2))

if __name__ == '__main__':
    main()
