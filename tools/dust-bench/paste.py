"""Colle des poussières simulées sur de vrais ciels en trois couleurs.

Une poussière retire la même part de lumière dans les trois couleurs, une
nébuleuse non. Le ciel vient de Moana, sous un ciel très noir : la nébuleuse y
est trop contrastée. On la dilue, puis on ajoute du grain, pour retrouver les
niveaux mesurés sur de vrais empilements (voir GRAIN et RELIEF).

L'image est fabriquée entière, puis préparée comme une vraie (`prepare`).
"""

import json

import numpy as np
import torch
from scipy import ndimage as nd

from maps import flatten
from simulate import dust
from skies import FIELDS, TARGET

GRAIN = (0.0035, 0.015)  # par bloc et par couleur
RELIEF = (0.05, 0.4)  # part du ciel, dans les 5 % les plus contrastés
ZOOM = (1.0, 1.7)  # 0,59" par pixel chez Moana, souvent plus près de 1" ailleurs
# Sur les vrais empilements : 0,4 à 0,9 % le plus souvent, et un quart de grandes poussières.
PALE, ANY = (0.0035, 0.012), (0.003, 0.03)
RADIUS = (4, 42)
SCAR = 675  # Au-delà de cette colonne, la série « new » garde une poussière mal corrigée par son flat.
BANDS = (1.5, 5, 0)  # Largeurs, en blocs, qui séparent grain, petites et grandes structures.
DENSE = 128  # côté, en blocs, d'une zone qui reçoit en moyenne une poussière


def nostars(z):
    """Étoiles : points plus clairs que leur voisinage, remplacés par lui."""
    for size in (5, 9):
        middle = nd.median_filter(z, size, mode="nearest")
        gap = z - middle
        hot = nd.binary_dilation(gap > 4 * 1.4826 * np.median(np.abs(gap)))
        z = np.where(hot, middle, z)
    return z


def prepare(z):
    """Même préparation pour une vraie image et une image fabriquée : fond plat, sans étoiles."""
    return np.stack([flatten(nostars(flatten(c))) for c in z]).astype("f4")


def weights(z):
    """Trois poids de somme 1 : l'ombre, commune aux couleurs, reste entière et le reste varie le moins."""
    s = z.reshape(3, -1)
    calm = (np.abs(s) < np.percentile(np.abs(s), 97, axis=1)[:, None]).all(0)
    w = np.linalg.solve(np.cov(s[:, calm]) + np.eye(3) * 1e-10, np.ones(3))
    return w / w.sum()


def mix(z):
    """Mélange des couleurs qui efface la nébuleuse, séparément pour chaque taille de détail.

    Un seul jeu de poids effacerait les grands nuages en multipliant le grain,
    jusqu'à cinq fois sur IC 5070. Même principe que les cartes du fond
    cosmologique : combinaison linéaire interne, bande par bande.
    """
    out, last = 0, z
    for width in BANDS:
        wide = np.stack([nd.gaussian_filter(c, width) for c in last]) if width else np.zeros_like(z)
        out = out + np.tensordot(weights(last - wide), last - wide, 1)
        last = wide
    return out


def calm(image):
    """Retire le grain, garde les filaments nets : sinon la nébuleuse diluée resterait trop pâle."""
    for width in (1, 2):
        wide = nd.gaussian_filter(image, width)
        fine = image - wide
        limit = 3 * 1.4826 * np.median(np.abs(fine))
        image = wide + np.sign(fine) * np.maximum(np.abs(fine) - limit, 0)
    return image


def skies(only="*"):
    """Excès de lumière au-dessus du ciel, par champ et par filtre, étoiles à part."""
    out = {}
    for path in sorted(TARGET.glob(f"{only}.npz")):
        saved = np.load(path)
        planes = saved["sky"]
        known = [np.isfinite(planes).all(0).mean(a) for a in (1, 0)]
        rows, cols = (k > 0.98 * k.max() for k in known)  # Bords communs aux poses.
        if FIELDS.get(path.stem, [""])[0] == "new":
            cols[SCAR:] = False
        planes = planes[:, rows][:, :, cols]
        planes = np.where(np.isfinite(planes), planes, np.nanmedian(planes, (1, 2), keepdims=True))
        planes = planes / np.percentile(planes, 5, axis=(1, 2), keepdims=True) - 1
        soft = np.stack([nostars(c) for c in planes])
        # Une étoile brille dans toutes les couleurs, un filament de nébuleuse non.
        star = nd.binary_dilation((planes > soft).all(0))
        soft = np.where(star, soft, planes)
        stars = planes - soft
        out[path.stem] = (np.stack([calm(c) for c in soft]), stars, list(json.loads(str(saved["info"]))))
    return out


def grain(image):
    fine = image - nd.gaussian_filter(image, 1.5)
    return 1.4826 * np.median(np.abs(fine - np.median(fine))) / 0.94


def background(source, rng):
    """Un ciel sans poussière : lumière des trois couleurs, ciel à 1."""
    zoom = rng.uniform(*ZOOM)
    size = [int(s / zoom) for s in source[0].shape[1:]]
    where = np.meshgrid(*(np.linspace(0, s - 1, n) for s, n in zip(source[0].shape[1:], size)), indexing="ij")
    turn, flip = 2 * rng.integers(2), rng.choice([-1, 1])

    def view(planes):
        planes = [nd.map_coordinates(nd.gaussian_filter(c, 0.4 * (zoom - 1)), where, order=1) for c in planes]
        return np.rot90(np.stack(planes), turn, (1, 2))[:, :, ::flip]

    cut, stars = view(source[0]), view(source[1])
    if len(cut) == 2:  # Filtre deux bandes : le vert et le bleu voient surtout l'oxygène.
        # Dans les vraies images, les étoiles sont presque blanches.
        bright = [np.percentile(s, 99.5) for s in stars]
        gain = bright[1] / bright[0] * rng.uniform(0.8, 1.3)
        a, c = rng.uniform(0.1, 0.45), rng.uniform(0.7, 1.1)
        b = a * rng.uniform(0.4, 1)
        cut, stars = (np.stack([gain * h, o + a * h, c * o + b * h]) for h, o in (cut, stars))
    cut = cut - np.median(cut, (1, 2), keepdims=True)
    smooth = np.stack([nd.gaussian_filter(c, 2) for c in cut])
    strong = np.percentile(np.abs(smooth), 95, axis=(1, 2)).max() + 1e-6
    noise = np.exp(rng.uniform(*np.log(GRAIN))) * rng.uniform([1, 0.55, 0.8], [1.2, 0.8, 1.2])
    share = np.exp(rng.uniform(*np.log(RELIEF))) / strong
    # Le grain d'origine ne doit pas dépasser celui que l'on veut obtenir.
    own = np.array([grain(c) for c in cut])
    share = min(share, 0.8 * (noise / own).min(), 1)
    missing = np.sqrt(np.maximum(noise**2 - (share * own) ** 2, 0))[:, None, None]
    common = rng.uniform(0.4, 0.7)
    shared = common * rng.normal(size=cut.shape[1:]) + np.sqrt(1 - common**2) * rng.normal(size=cut.shape)
    light = 1 + share * cut + min(1, share * rng.uniform(2, 8)) * stars + missing * shared
    # Sans flat : coins sombres, et un voile un peu différent par couleur.
    y, x = np.meshgrid(*(np.linspace(-1, 1, n) for n in light.shape[1:]), indexing="ij")
    corner = 1 - rng.uniform(0.05, 0.45) * ((x - rng.normal(0, 0.08)) ** 2 + (y - rng.normal(0, 0.08)) ** 2) / 2
    veil = 1 + sum(rng.normal(0, 0.03, (3, 1, 1)) * v for v in (x, y))
    return np.maximum(light * veil, 0.05) * corner


def paste(source, rng):
    """Image fabriquée en logarithme, son corrigé (perte, ombres, halos, poids) et ses poussières."""
    light = background(source, rng)
    h, w = light.shape[1:]
    torch.manual_seed(int(rng.integers(1 << 31)))
    # Souvent les poussières d'un même appareil sont toutes pâles.
    depths = PALE if rng.random() < 0.7 else ANY
    count = crowd(h, w, rng)
    *answer, places = dust(1, "cpu", (h, w), RADIUS, depths, count)
    answer = np.concatenate([a[0].numpy() for a in answer])
    return np.log(light) + answer[0], answer, places[0].numpy()


def crowd(h, w, rng):
    """Nombre de poussières d'une image."""
    return 1 + rng.poisson(h * w / DENSE**2 * rng.uniform(0.3, 1.5))
