"""Fabrique des morceaux de flat dont la réponse est connue.

Unités : blocs de 6 px, logarithme de la lumière. Une perte de 2 % vaut -0,02.
Une poussière hors du plan net projette l'ombre de l'ouverture du télescope :
un disque, percé si un miroir secondaire la cache. Tout un morceau partage donc
le même trou central.

Grain et profondeurs suivent les vrais flats jugés par Arnaud : grain de 0,08 à
0,14 % le plus souvent, petites poussières de 0,2 à 1,2 %.
"""

import math

import numpy as np
import torch
import torch.nn.functional as F

SIZE = 128  # blocs, soit 768 px
CUT = 0.35  # part des poussières coupées par un bord de l'image
STRENGTH = (0.6, 3)  # flat trop faible ou trop fort : celui de Sh2-129 retire près de trois fois trop


def between(low, high, shape, device, log=False):
    u = torch.rand(shape, device=device)
    return low * (high / low) ** u if log else low + (high - low) * u


def chance(p, shape, device):
    return torch.rand(shape, device=device) < p


def visible(net, back, area, depth, faint, sign):
    """Part d'une poussière encore visible dans l'image, du côté sombre (-1) ou clair (+1).

    Une seule règle pour l'ombre et le halo, sans regarder comment le défaut est né :
    ce qui reste compte entièrement dès la plus pâle poussière que l'on veut trouver,
    et l'endroit où ombre et halo s'annulent ne compte pas. Le trou d'un anneau,
    où rien ne s'annule, garde l'étiquette de son anneau.
    """
    strong = ((sign * net * area).amax((2, 3), keepdim=True) / faint).clamp(0, 1)
    crossed = (back / (0.3 * depth)).clamp(0, 1)
    side = (4 * sign * net / (back + 1e-9)).clamp(0, 1)
    return area * strong * (1 - crossed * (1 - side))


def dust(count, device, shape=(SIZE, SIZE), radius=(4, 36), depths=(0.0015, 0.09), most=5):
    """Perte exacte (négative sous une ombre, positive sous un halo), surfaces d'ombre
    et de halo, poids, et place des poussières visibles : x, y, rayon, visible ou non.

    Le poids rend les poussières plus égales : par pixels, une petite compterait
    jusqu'à 80 fois moins qu'une grande, et le réseau la négligerait.

    Les poses et le flat voient les mêmes poussières, mais pas toujours à la même
    place. Pendant les poses, une poussière peut bouger : l'empilement garde la
    moyenne de ses positions. Si le flat la voit ailleurs, il laisse un halo. S'il
    la voit trop faible ou trop forte, il reste une ombre ou un halo sur place.
    """
    each, scene = (count, most, 1, 1), (count, 1, 1, 1)
    h, w = shape
    y = (torch.arange(h, device=device) + 0.5)[None, None, :, None]
    x = (torch.arange(w, device=device) + 0.5)[None, None, None, :]
    r = between(*radius, each, device, log=True)
    # Deux ou trois distances au capteur : des tailles proches entre voisines.
    r = torch.where(chance(0.6, each, device), r[:, :1] * between(0.9, 1.1, each, device), r)
    cx, cy = between(0, w, each, device), between(0, h, each, device)
    # Une sur trois est coupée par un bord de l'image, le plus souvent près de la moitié.
    cut, wall = chance(CUT, each, device), torch.randint(4, each, device=device)
    over = between(-0.6, 0.6, each, device) * r
    cx = torch.where(cut & (wall == 0), over, torch.where(cut & (wall == 1), w - over, cx))
    cy = torch.where(cut & (wall == 2), over, torch.where(cut & (wall == 3), h - over, cy))
    turn, flat = between(0, math.pi, each, device), between(0.88, 1, each, device)
    waves = [(k, between(0, 0.02, each, device), between(0, 6.3, each, device)) for k in (2, 3, 5)]
    soft = between(0.03, 0.11, each, device) + 0.5 / r
    # Trou : même rapport pour toute l'image, décalé loin de l'axe. Mesuré sur les vraies
    # poussières validées : 0,31 à 0,45 et presque toujours clair, ou pas de trou (lunette).
    hole = between(0.29, 0.5, scene, device)
    side, way = between(0, 0.15, scene, device), between(0, 6.3, scene, device)
    lens = chance(0.25, scene, device)
    open_ = torch.where(lens, torch.zeros(each, device=device), between(0.75, 1, each, device))
    tilt, lean = between(0, 0.35, each, device), between(0, 6.3, each, device)
    # Diffraction : un liseré clair borde souvent les petites ombres, parfois avec un centre clair.
    rim = between(0, 0.45, each, device) * chance(0.6, each, device) * (r < 14)
    core = between(0, 0.9, each, device) * chance(0.5, each, device) * (r < 14) * (~lens)
    depth = between(*depths, each, device, log=True)

    def shadow(dx, dy):
        """Perte et surface d'une poussière déplacée de (dx, dy) blocs."""
        u, v = x - cx - dx, y - cy - dy
        p, q = u * turn.cos() + v * turn.sin(), (v * turn.cos() - u * turn.sin()) / flat
        angle, d = torch.atan2(q, p), torch.hypot(p, q) / r
        edge = 1 + sum(a * torch.cos(k * angle + b) for k, a, b in waves)
        disc = torch.sigmoid((edge - d) / soft)
        inner = torch.hypot(p / r - side * way.cos(), q / r - side * way.sin())
        ring = (disc - open_ * torch.sigmoid((hole - inner) / soft)).clamp(min=0)
        ring = ring * (1 + tilt * torch.cos(angle + lean))
        ring = ring - rim * torch.exp(-(((d - edge - 0.18) / (0.08 + 0.6 / r)) ** 2))
        ring = ring - core * torch.exp(-((inner / (0.6 * hole)) ** 2))
        return depth * ring, disc

    def shift(most):
        way, far = between(0, 6.3, each, device), between(0.15, most, each, device)
        # Le plus souvent tout l'ensemble bouge, parfois un seul grain.
        way = torch.where(chance(0.75, each, device), way[:, :1], way)
        far = torch.where(chance(0.75, each, device), far[:, :1] * r[:, :1] / r, far)
        return far * r * way.cos(), far * r * way.sin()

    # Une image sur trois n'a pas de flat. Sinon le flat ne correspond pas aux poses.
    wrong = chance(0.6, scene, device)
    in_light = ~wrong | chance(0.65, each, device)
    in_flat = wrong & chance(0.75, each, device)

    # Poses : une place fixe, deux places, ou une traînée continue.
    moves = chance(0.2, scene, device) | chance(0.1, each, device)
    trail = chance(0.5, each, device)
    mx, my = shift(2.2)
    split = between(0.2, 0.8, each, device)
    steps = 4
    light, covered = 0, torch.zeros(count, most, h, w, device=device)
    for k in range(steps):
        far = torch.where(trail, 0.6 * k / (steps - 1), float(k > 0)) * moves
        part = torch.where(trail | ~moves, 1 / steps, split if k == 0 else (1 - split) / (steps - 1))
        loss, disc = shadow(far * mx, far * my)
        light = light + part * torch.exp(-loss)
        covered = torch.maximum(covered, disc)
    light, covered = torch.log(light) * in_light, covered * in_light

    # Flat : la même poussière au même endroit s'annule, sinon elle devient un halo.
    fx, fy = shift(2.5)
    kept = chance(0.45, scene, device)  # Bien placée : seule compte la force du flat.
    fx, fy = fx * ~kept, fy * ~kept
    loss, disc = shadow(fx, fy)
    over, disc = loss * between(*STRENGTH, scene, device, log=True) * in_flat, disc * in_flat
    net, back = light + over, torch.maximum(-light, over).clamp(min=0)
    dark = visible(net, back, covered, depth, depths[0], -1)
    bright = visible(net, back, disc, depth, depths[0], 1)
    share = (16 / r).clamp(min=1) ** 2
    weight = 1 + ((share - 1) * torch.maximum(dark, bright)).amax(1, keepdim=True)
    seen = torch.maximum(dark, bright).amax((2, 3), keepdim=True) > 0.5
    # Un halo sans ombre est là où le flat l'a mis.
    only = ~in_light
    places = torch.cat([cx + only * fx, cy + only * fy, r, seen], 2)[..., 0]
    return net.sum(1, keepdim=True), dark.amax(1, keepdim=True), bright.amax(1, keepdim=True), weight, places


def field(count, cells, device, shape):
    """Variation douce et aléatoire, d'autant plus large que la grille est grossière."""
    grid = torch.randn(count, 1, cells, cells, device=device)
    return F.interpolate(grid, size=shape, mode="bilinear", align_corners=True)


def ground(count, device, size):
    """Flat sans poussière : grain, nuages pâles, pente, pixels isolés."""
    shape = (count, 1, 1, 1)
    noise = between(0.0004, 0.004, shape, device, log=True)
    z = noise * torch.randn(count, 1, *size, device=device)
    for cells, most in ((4, 0.004), (7, 0.002), (14, 0.0012), (28, 0.0008)):
        z = z + between(most / 40, most, shape, device, log=True) * field(count, cells, device, size)
    # Pièges : nuages irréguliers, sombres ou clairs, qui ne sont pas des ombres nettes.
    for cells in (7, 11, 17, 26):
        cloud = (field(count, cells, device, size) - between(0.3, 1.5, shape, device)).clamp(min=0)
        strong = between(0.0005, 0.012, shape, device, log=True) * chance(0.3, shape, device)
        z = z - strong * cloud * torch.where(chance(0.7, shape, device), 1.0, -1.0)
    y, x = (torch.linspace(-1, 1, n, device=device) for n in size)
    z = z + 0.003 * (torch.randn(shape, device=device) * x + torch.randn(shape, device=device) * y[:, None])
    hot = torch.rand(count, 1, *size, device=device) < 0.0001
    return z + hot * between(-0.02, 0.05, (count, 1, *size), device)


class Scenes:
    """Images entières fabriquées par bank.py, lues par morceaux.

    Une fois sur quatre, le morceau touche un bord de l'image et montre une
    poussière coupée. Deux fois sur cinq, il montre une poussière dans le cadre.
    Sinon il tombe au hasard, souvent sur du ciel vide.
    """

    def __init__(self, paths, device):
        self.device, self.scenes = device, []
        for path in paths:
            saved = np.load(path)
            maps = torch.as_tensor(np.concatenate([saved["views"], saved["answer"]]), device=device)
            x, y, r, seen = saved["places"].T
            h, w = maps.shape[1:]
            wall = np.minimum.reduce([x, y, w - x, h - y])
            inside = (seen > 0) & (x > 0) & (y > 0) & (x < w) & (y < h)
            self.scenes.append((maps, saved["places"][inside & (wall < 0.6 * r)], saved["places"][inside & (wall >= 0.6 * r)]))

    def corner(self, shape, spot):
        """Coin du morceau. Une poussière qui touche un bord entraîne le morceau contre lui."""
        out = []
        for n, c in zip(shape, spot[1::-1]):
            r = spot[2]
            free = c - SIZE * np.random.uniform(0.15, 0.85)
            free = 0 if c < 0.6 * r else n - SIZE if n - c < 0.6 * r else free
            out.append(int(np.clip(free, 0, n - SIZE)))
        return out

    def one(self):
        want = np.random.rand()
        while True:
            maps, cut, whole = self.scenes[np.random.randint(len(self.scenes))]
            shape, spots = maps.shape[1:], cut if want < 0.25 else whole
            if want >= 0.65:
                i, j = (np.random.randint(n - SIZE + 1) for n in shape)
            elif len(spots):
                i, j = self.corner(shape, spots[np.random.randint(len(spots))])
            else:
                continue
            part = torch.rot90(maps[:, i : i + SIZE, j : j + SIZE], np.random.randint(4), (1, 2))
            return part.flip(1) if np.random.rand() < 0.5 else part

    def take(self, count):
        return torch.stack([self.one() for _ in range(count)]).float()


def batch(count, device, flats, skies):
    """Entrée (deux vues), perte exacte, surfaces (ombre, halo), et poids. Moitié flats, moitié ciels."""
    many = count // 2
    maps = torch.cat([flats.take(count - many), skies.take(many)])
    z, truth, area, weight = maps[:, :2], maps[:, 2:3], maps[:, 3:5], maps[:, 5:]
    shape = (count, 1, 1, 1)
    sky = torch.arange(count, device=device).view(shape) >= count - many
    # Une fois sur quatre, l'image est monochrome : pas de mélange possible.
    z = torch.where(sky & chance(0.25, shape, device), z[:, :1], z)
    # Flats : un peu de grain en plus, une fois sur deux. D'autres caméras, moins de poses.
    extra = between(0.0003, 0.003, shape, device, log=True) * chance(0.5, shape, device) * ~sky
    return z + extra * torch.randn_like(z[:, :1]), truth, area, weight
