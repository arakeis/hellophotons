"""Entraîne le réseau sur des poussières simulées, posées sur de vrais fonds.

Usage : train.py [--steps 3000] [--seed 1] [--name essai] [--start j1]

La moitié des scènes montrent un vrai ciel, l'autre un flat (bank.py). Aucun ciel
de l'épreuve n'y figure : la réserve les refuse.

Aucune image d'Arnaud ni de l'examen n'entre ici.
"""

import argparse
import time

import numpy as np
import torch
from torch.nn import functional as F

from bank import BANK
from flats import ROOT
from network import Network, restore, squash
from simulate import Scenes, batch

OUT = ROOT / "target/diagnostics/dust-train"


def cost(out, truth, area, known):
    """Forme de l'ombre, puis certitude. Inventer coûte deux fois plus que manquer."""
    gap = out[:, :1] - squash(truth)
    empty = truth.abs() < 0.0002
    weight = 1 + 4 * (truth.abs() > 0.0005) + 1.0 * empty
    sure = F.binary_cross_entropy_with_logits(out[:, 1:], area, weight=known * (1 + 1.0 * (area < 0.5)))
    # La forme pèse plus : une poussière trouvée mais mal dessinée se corrige mal.
    return 3 * (known * weight * gap.abs()).mean() + sure


def train(steps, seed, start=None, count=32, device="mps"):
    torch.manual_seed(seed)
    np.random.seed(seed)
    network = (restore(OUT / f"{start}.pt", 3, 2) if start else Network(inputs=2)).to(device)
    flats, skies = (Scenes(sorted(BANK.glob(f"{kind}-*.npz")), device) for kind in ("flat", "ciel"))
    print(len(flats.scenes), "flats et", len(skies.scenes), "ciels fabriqués", flush=True)
    optimizer = torch.optim.AdamW(network.parameters(), 3e-3, weight_decay=1e-4)
    plan = torch.optim.lr_scheduler.OneCycleLR(optimizer, 3e-3, total_steps=steps)
    # Le réseau gardé est la moyenne glissante des derniers : il dépend moins du tirage.
    calm = torch.optim.swa_utils.AveragedModel(
        network, multi_avg_fn=torch.optim.swa_utils.get_ema_multi_avg_fn(0.998), use_buffers=True
    )
    began, total = time.time(), 0.0
    for step in range(1, steps + 1):
        z, truth, area, known = batch(count, device, flats, skies)
        loss = cost(network(z), truth, area, known)
        optimizer.zero_grad()
        loss.backward()
        torch.nn.utils.clip_grad_norm_(network.parameters(), 1.0)
        optimizer.step()
        plan.step()
        calm.update_parameters(network)
        total += loss.detach()
        if step % max(1, steps // 10) == 0:
            print(f"{step:5} écart {total.item() / (steps // 10):.4f}  {time.time() - began:.0f} s", flush=True)
            total = 0.0
    return calm.module.eval().cpu()


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--steps", type=int, default=3000)
    parser.add_argument("--seed", type=int, default=1)
    parser.add_argument("--name", default="essai")
    parser.add_argument("--start", help="réseau dont reprendre les poids")
    args = parser.parse_args()
    network = train(args.steps, args.seed, args.start)
    print(sum(p.numel() for p in network.parameters()), "paramètres")
    torch.save(network.state_dict(), OUT / f"{args.name}.pt")
