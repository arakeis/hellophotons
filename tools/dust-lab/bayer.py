"""Mosaïques de Bayer. Le dématriçage sert à la mesure et à l’affichage."""

import numpy as np

PATTERNS = ("RGGB", "GRBG", "GBRG", "BGGR")
KEYS = ("BAYERPAT", "COLORTYP", "XBAYROFF", "YBAYROFF")


def _text(value):
    return "".join(str(value or "").strip("' ").upper().split())


def shifted(pattern, keywords):
    """Sur une grille de période deux, le décalage est son propre inverse."""
    phase = 0
    for key, bit in (("XBAYROFF", 1), ("YBAYROFF", 2)):
        offset = float(_text(keywords.get(key)) or 0)
        if not offset.is_integer():
            raise ValueError(f"Décalage Bayer {key} non entier.")
        phase |= (int(offset) & 1) * bit
    return "".join(pattern[i ^ phase] for i in range(4))


def pattern_for(keywords, cfa=None):
    """Motif à l’origine du tableau, après les décalages de la fenêtre du capteur."""
    pattern = _text(keywords.get("BAYERPAT"))
    if not pattern and _text(keywords.get("COLORTYP")) in PATTERNS:
        pattern = _text(keywords["COLORTYP"])
    if pattern in ("MONO", "NONE", "RGB"):
        pattern = ""
    if pattern:
        if pattern not in PATTERNS:
            raise ValueError(
                f"Matrice de Bayer inconnue ({pattern}). Motifs acceptés : RGGB, GRBG, GBRG et BGGR."
            )
        pattern = shifted(pattern, keywords)
    if cfa is not None:
        native = _text(cfa.get("pattern"))
        if native not in PATTERNS or any(cfa.get(k, "2") != "2" for k in ("width", "height")):
            raise ValueError(
                "Seules les matrices de Bayer RVB de 2 × 2 pixels sont prises en charge."
            )
        if pattern and pattern != native:
            raise ValueError("Le motif de Bayer du XISF contredit ses mots-clés FITS.")
        pattern = native
    return pattern or None


def demosaic(image, pattern):
    """Interpolation bilinéaire à la taille du capteur, bords réfléchis sans changer de phase."""
    if not pattern:
        return image
    plane = image.squeeze().astype("f", copy=False)
    h, w = plane.shape
    padded = np.pad(plane, 1, mode="reflect")
    rgb = np.empty((3, h, w), dtype="f")
    for pos, color in enumerate(pattern):
        y, x = divmod(pos, 2)

        def sample(dy, dx, y=y, x=x):
            return padded[1 + y + dy : 1 + h + dy : 2, 1 + x + dx : 1 + w + dx : 2]

        site = rgb[:, y::2, x::2]
        site["RGB".index(color)] = sample(0, 0)
        across = sample(0, -1) + sample(0, 1)
        down = sample(-1, 0) + sample(1, 0)
        if color == "G":
            site["RGB".index(pattern[pos ^ 1])] = across * 0.5
            site["RGB".index(pattern[pos ^ 2])] = down * 0.5
        else:
            site[1] = (across + down) * 0.25
            site[2 if color == "R" else 0] = (
                sample(-1, -1) + sample(-1, 1) + sample(1, -1) + sample(1, 1)
            ) * 0.25
    return rgb
