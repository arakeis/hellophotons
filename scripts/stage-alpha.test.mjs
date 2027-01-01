import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { mkdtemp, mkdir, readFile, readdir, rm, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { test } from "node:test";
import { checksums, stageAlpha } from "./stage-release.mjs";

const hash = data => createHash("sha256").update(data).digest("hex");

async function fixture(t) {
  const root = await mkdtemp(join(tmpdir(), "hp-alpha-"));
  t.after(() => rm(root, { force: true, recursive: true }));
  const output = join(root, "distribution");
  async function files(platform, contents) {
    const dir = join(root, "HelloPhotons-" + platform);
    await mkdir(dir);
    for (const [file, value] of Object.entries(contents)) {
      await writeFile(join(dir, file), typeof value === "string" ? value : JSON.stringify(value));
    }
    return dir;
  }
  const runtime = { passed: true };
  for (const [cpu, arch] of [["arm64", "aarch64"], ["x86_64", "x86_64"]]) {
    await files("darwin-" + arch, {
      "HelloPhotons.dmg": cpu,
      "macos-runtime.json": { version: "0.1.1", architecture: cpu, rosetta: false, runtime,
        minimumSystemVersion: "13.0", dmgSha256: hash(cpu) },
    });
  }
  const win = await files("windows-x86_64", {
    "HelloPhotons_0.1.1_x64-setup.exe": "windows",
    "windows-runtime.json": { runtime, installerSha256: hash("windows") },
  });
  const linux = await files("linux-x86_64", {
    "HelloPhotons_0.1.1_amd64.deb": "deb", "HelloPhotons_0.1.1_amd64.AppImage": "image",
    "linux-runtime.json": {
      deb: { runtime, sha256: hash("deb") }, appimage: { runtime, sha256: hash("image"), fuseMounts: ["test"] },
    },
    "appimage-notices.tar.gz": "notices",
    "appimage-inventory.json": { sha256: hash("image"), noticeArchiveSha256: hash("notices") },
  });
  return { arm: join(root, "HelloPhotons-darwin-aarch64"), win, linux, output,
    stage: () => stageAlpha("0.1.1", "20261231", root, output) };
}

test("les cinq paquets et les notices de l’alpha gardent les octets testés", async t => {
  const { stage, output } = await fixture(t);
  await stage();
  assert.equal((await readdir(output)).length, 7);
  const name = "HelloPhotons-0.1.1-alpha-20261231-macos-arm64.dmg";
  assert.equal(await readFile(join(output, name), "utf8"), "arm64");
  await checksums(output);
  assert.ok((await readFile(join(output, "SHA256SUMS.txt"), "utf8")).includes(hash("arm64") + "  " + name + "\n"));
  await assert.rejects(stage(), { code: "EEXIST" });
});

test("une copie différente, un doublon ou un rapport d’une autre cible bloquent le lot", async t => {
  const { stage, arm, win, linux, output } = await fixture(t);
  const report = join(arm, "macos-runtime.json");
  const original = JSON.parse(await readFile(report));
  for (const change of [{ version: "0.2.0" }, { architecture: "x86_64" }, { rosetta: true },
    { minimumSystemVersion: "10.13" }, { runtime: { passed: false } }, { distribution: {} }]) {
    await writeFile(report, JSON.stringify({ ...original, ...change }));
    await assert.rejects(stage(), /incorrect|ne correspond pas/);
  }
  await writeFile(report, JSON.stringify(original));
  await writeFile(join(arm, "autre.dmg"), "autre");
  await assert.rejects(stage(), /exactement/);
  await rm(join(arm, "autre.dmg"));
  for (const path of [join(arm, "HelloPhotons.dmg"), join(win, "HelloPhotons_0.1.1_x64-setup.exe"),
      join(linux, "HelloPhotons_0.1.1_amd64.deb"), join(linux, "HelloPhotons_0.1.1_amd64.AppImage")]) {
    const before = await readFile(path);
    await writeFile(path, "remplacé");
    await assert.rejects(stage(), /ne correspond pas/);
    await writeFile(path, before);
  }
  await rm(report);
  await assert.rejects(stage(), /exactement/);
  await assert.rejects(readdir(output), { code: "ENOENT" });
});
