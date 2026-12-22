#!/usr/bin/env python3
"""Prépare une copie ONNX à lot fixe, via l’outil public ONNX Runtime.

Le modèle officiel et le code GraXpert restent inchangés. La CLI GraXpert exige
un alias numérique ; 0.0.1 reste inférieur aux versions officielles connues.
"""
import argparse
import hashlib
import json
from pathlib import Path
import subprocess
import sys
import tempfile

SOURCE_SHA = "e61c880e7fb955917e91141660e66801c9de5c4f3d9946dc449e5a7dd7346563"
ALIAS = "0.0.1"


def digest(path):
    with path.open("rb") as stream:
        return hashlib.file_digest(stream, "sha256").hexdigest()


def tensors(model):
    value = hashlib.sha256()
    for tensor in model.graph.initializer:
        value.update(tensor.SerializeToString())
    return value.hexdigest()


def prepare(root):
    source = root / "3.0.2/model.onnx"
    if digest(source) != SOURCE_SHA:
        raise RuntimeError("Le modèle source diffère de la version 3.0.2 validée ; aucune écriture.")
    target = root / ALIAS
    if target.exists():
        metadata = json.loads((target / "hellophotons-model.json").read_text())
        if (metadata.get("sourceSha256") == SOURCE_SHA
                and metadata.get("fixedSha256") == digest(target / "model.onnx")
                and metadata.get("batchSize") == 1
                and metadata.get("weightsUnchanged") is True
                and metadata.get("graphNodesUnchanged") is True):
            return metadata
        raise RuntimeError("L’alias local est occupé par une autre copie ; aucune écriture.")
    import onnx
    with tempfile.TemporaryDirectory(prefix="hp-graxpert-coreml-") as temporary:
        fixed = Path(temporary) / "model.onnx"
        subprocess.run([sys.executable, "-m", "onnxruntime.tools.make_dynamic_shape_fixed",
                        "--dim_param", "batch_size", "--dim_value", "1", str(source), str(fixed)], check=True)
        original, model = onnx.load(source), onnx.load(fixed)
        if tensors(original) != tensors(model):
            raise RuntimeError("Les poids ont changé ; copie refusée.")
        if [node.SerializeToString() for node in original.graph.node] != [node.SerializeToString() for node in model.graph.node]:
            raise RuntimeError("Les nœuds ont changé ; copie refusée.")
        if model.graph.input[0].type.tensor_type.shape.dim[0].dim_value != 1:
            raise RuntimeError("La dimension du lot n’est pas fixée à 1.")
        metadata = {"baseModel": "3.0.2", "localCliAlias": ALIAS, "officialRelease": False,
                    "batchSize": 1, "weightsUnchanged": True, "graphNodesUnchanged": True,
                    "weightsSha256": tensors(original), "sourceSha256": SOURCE_SHA,
                    "fixedSha256": digest(fixed), "reference": "https://github.com/Steffenhir/GraXpert/pull/256",
                    "method": "ONNX Runtime make_dynamic_shape_fixed --dim_param batch_size --dim_value 1"}
        # Le dossier final ne devient visible qu’avec le modèle et son manifeste.
        import shutil
        staged = Path(tempfile.mkdtemp(prefix=".hp-coreml-", dir=root.parent))
        try:
            shutil.copyfile(fixed, staged / "model.onnx")
            (staged / "hellophotons-model.json").write_text(json.dumps(metadata, indent=2))
            staged.rename(target)
        finally:
            if staged.exists():
                shutil.rmtree(staged)
        return metadata


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--models-root", type=Path, default=Path.home() / "Library/Application Support/GraXpert/denoise-ai-models")
    arguments = parser.parse_args()
    try:
        print(json.dumps(prepare(arguments.models_root), indent=2))
    except (OSError, ValueError, RuntimeError, subprocess.CalledProcessError) as error:
        parser.exit(1, f"Erreur : {error}\n")
