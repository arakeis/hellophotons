"""Contrôles hors ligne de la liste de référence et du lot local."""

import hashlib
from pathlib import Path
from tempfile import TemporaryDirectory
import unittest
from unittest.mock import patch
from zipfile import ZipFile

import release_reference as ref


class Reference(unittest.TestCase):
    def setUp(self):
        temp = TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.root = Path(temp.name)
        self.names = ref.expected_files("1.2.3", "alpha", "20261231")
        self.output = self.root / "download"
        self.data = {name: name.encode() for name in sorted(self.names)}
        self.sums = "".join(f"{hashlib.sha256(data).hexdigest()}  {name}\n"
                            for name, data in self.data.items()).encode()

    def collect(self, extra=None):
        def fixture(_run, _tag, _commit, dest):
            with ZipFile(dest, "x") as archive:
                archive.writestr(ref.SUMS, self.sums)
                for name, data in self.data.items():
                    archive.writestr(name, data)
                if extra:
                    archive.writestr(extra, b"extra")
        with patch.object(ref, "ROOT", self.root), patch.object(ref, "download", fixture), \
                patch.object(ref.subprocess, "check_output", side_effect=["test", "2026-12-31"]):
            ref.collect("v1.2.3", 1, "alpha", self.output)

    def test_exact_package_and_immutable_reference(self):
        self.collect()
        reference = self.root / "docs/distribution/v1.2.3" / ref.SUMS
        self.assertEqual(reference.read_bytes(), self.sums)
        ref.verify_files(self.output, self.sums)
        self.output = self.root / "other"
        self.sums = b"".join(reversed(self.sums.splitlines(keepends=True)))
        with self.assertRaisesRegex(ValueError, "existe déjà"):
            self.collect()
        self.assertFalse(self.output.exists())

    def test_unexpected_and_modified_files(self):
        with self.assertRaisesRegex(ValueError, "noms attendus"):
            self.collect("../unexpected.dmg")
        self.data[next(iter(self.data))] = b"changed"
        with self.assertRaisesRegex(ValueError, "différent"):
            self.collect()
        self.assertFalse(self.output.exists())
        self.assertFalse((self.root / "docs").exists())

    def test_rejects_bad_lists(self):
        for bad in (b"", self.sums * 2, self.sums.replace(b"  Hello", b"  ../Hello"), b"  wrong\n"):
            with self.assertRaises(ValueError):
                ref.parse_sums(bad)


if __name__ == "__main__":
    unittest.main()
