import assert from "node:assert/strict";
import { mkdtempSync, readFileSync, readdirSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import test from "node:test";
import { manifest, prepare } from "../scripts/astap.mjs";

test("ASTAP extrait hors ligne les quatre binaires vérifiés et identifiés dans les crédits", () => {
  const dir = mkdtempSync(join(tmpdir(), "hp-test-astap-"));
  try {
    for (const target of ["aarch64-apple-darwin", "x86_64-apple-darwin", "x86_64-pc-windows-msvc", "x86_64-unknown-linux-gnu"]) {
      prepare(target, dir);
    }
    assert.equal(readdirSync(dir).length, 4);
    assert.throws(() => prepare("unknown", dir), /ASTAP/);
    const credits = readFileSync(new URL("../index.html", import.meta.url), "utf8");
    assert.ok(credits.includes("ASTAP CLI " + manifest.version));
    assert.ok(credits.includes(manifest.source));
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});
