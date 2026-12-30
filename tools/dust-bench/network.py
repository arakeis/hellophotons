"""Petit réseau en U : deux vues réduites entrent, trois cartes sortent.

Les vues sont l'image grise et l'image aux couleurs mélangées. Un flat ou une
image monochrome n'a pas de couleur : la vue grise sert alors deux fois.

La première dessine la lumière perdue, ou rendue en trop par un flat. Les deux
autres donnent la certitude d'une ombre et celle d'un halo en chaque point.

Entrée et sortie sont comprimées par asinh : une perte de 0,2 % et une perte de
10 % comptent toutes les deux, sans que la seconde écrase la première.
"""

import torch
from torch import nn
from torch.nn import functional as F

UNIT = 0.0015  # perte à partir de laquelle l'échelle se comprime


def squash(z):
    return torch.asinh(z / UNIT)


def unsquash(s):
    return torch.sinh(s) * UNIT


def block(a, b):
    layers = []
    for i, o in ((a, b), (b, b)):
        layers += [nn.Conv2d(i, o, 3, padding=1, padding_mode="replicate", bias=False), nn.BatchNorm2d(o), nn.ReLU()]
    return nn.Sequential(*layers)


class Network(nn.Module):
    def __init__(self, widths=(12, 20, 32, 48, 64), outputs=3, inputs=1):
        super().__init__()
        self.inputs = inputs
        self.down = nn.ModuleList(block(a, b) for a, b in zip((inputs, *widths), widths))
        self.up = nn.ModuleList(block(a + b, a) for a, b in zip(widths, widths[1:]))
        self.last = nn.Conv2d(widths[0], outputs, 1)

    def forward(self, z):
        x, kept = squash(z[:, : self.inputs].expand(-1, self.inputs, -1, -1)), []
        for i, layer in enumerate(self.down):
            x = layer(F.avg_pool2d(x, 2) if i else x)
            kept.append(x)
        for i in reversed(range(len(self.up))):
            x = F.interpolate(x, size=kept[i].shape[-2:], mode="bilinear", align_corners=False)
            x = self.up[i](torch.cat([kept[i], x], 1))
        return self.last(x)

    def read(self, z):
        """Perte dans l'unité d'entrée, certitude d'ombre, certitude de halo."""
        out = self(z)
        halo = torch.sigmoid(out[:, 2:3]) if out.shape[1] > 2 else torch.zeros_like(out[:, :1])
        return unsquash(out[:, :1].clamp(-7, 7)), torch.sigmoid(out[:, 1:2]), halo


def restore(path, outputs=None, inputs=None):
    """Relit un réseau. Une sortie qu'il n'avait pas démarre à « rien ».

    Une vue de plus partage les poids de la première : la même image donnée deux
    fois rend d'abord le même résultat.
    """
    state = torch.load(path, weights_only=True)
    had = state["last.weight"].shape[0]
    outputs = outputs or had
    first = state["down.0.0.weight"]
    inputs = inputs or first.shape[1]
    if inputs > first.shape[1]:
        state["down.0.0.weight"] = first.repeat(1, inputs, 1, 1) / inputs
    network = Network(outputs=outputs, inputs=inputs)
    if outputs > had:
        fresh = network.state_dict()
        weight, bias = torch.zeros_like(fresh["last.weight"]), torch.full_like(fresh["last.bias"], -4.0)
        weight[:had], bias[:had] = state["last.weight"], state["last.bias"]
        state["last.weight"], state["last.bias"] = weight, bias
    network.load_state_dict(state)
    return network
