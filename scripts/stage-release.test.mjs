import assert from "node:assert/strict";
import { execFile } from "node:child_process";
import { createHash } from "node:crypto";
import { mkdtemp, mkdir, readFile, readdir, rm, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { test } from "node:test";
import { promisify } from "node:util";
import { stageRelease } from "./stage-release.mjs";

const run = promisify(execFile);

async function fixture(t) {
  const root = await mkdtemp(join(tmpdir(), "hp-release-"));
  t.after(() => rm(root, { force: true, recursive: true }));
  const destination = join(root, "stage");
  const artifacts = join(root, "ci");
  const pub = join(root, "updater.pub");
  const secret = join(root, "updater.key");
  await run("minisign", ["-GW", "-p", pub, "-s", secret]);
  const publicKey = (await readFile(pub)).toString("base64");
  const stage = (roadmap, base = "https://example.test/") =>
    stageRelease("0.1.1", base, artifacts, destination, roadmap, publicKey);
  const sign = async (file, version = "0.1.1") => {
    const raw = file + ".minisig";
    await run("minisign", ["-S", "-s", secret, "-m", file, "-x", raw, "-t", `version:${version}`]);
    await writeFile(file + ".sig", (await readFile(raw)).toString("base64"));
    await rm(raw);
  };
  const files = {
    "darwin-aarch64": ["HelloPhotons.app.tar.gz", "HelloPhotons.app.tar.gz.sig", "HelloPhotons.dmg"],
    "darwin-x86_64": ["HelloPhotons.app.tar.gz", "HelloPhotons.app.tar.gz.sig", "HelloPhotons.dmg"],
    "windows-x86_64": ["HelloPhotons_0.1.1_x64-setup.exe", "HelloPhotons_0.1.1_x64-setup.exe.sig"],
    "linux-x86_64": ["HelloPhotons_0.1.1_amd64.AppImage", "HelloPhotons_0.1.1_amd64.AppImage.sig", "HelloPhotons_0.1.1_amd64.deb"],
  };
  for (const [platform, list] of Object.entries(files)) {
    const folder = join(artifacts, `HelloPhotons-${platform}`, "bundle");
    await mkdir(folder, {recursive: true});
    const digest = createHash("sha256").update(platform + "\n").digest("hex");
    const runtime = { passed: true };
    if (platform.startsWith("darwin")) {
      // Données de test uniquement. Aucun certificat ni service Apple sollicité.
      await writeFile(join(folder, "macos-runtime.json"), JSON.stringify({
        version: "0.1.1", minimumSystemVersion: "13.0", runtime, dmgSha256: digest,
        architecture: platform.endsWith("aarch64") ? "arm64" : "x86_64", rosetta: false,
        distribution: { hardenedRuntime: true, notarized: true, team: "TESTTEAM01",
          appCodeDirectoryHash: digest.slice(0, 40), astapCodeDirectoryHash: digest.slice(0, 40), updaterSha256: digest },
      }));
    } else if (platform.startsWith("windows")) {
      await writeFile(join(folder, "windows-runtime.json"), JSON.stringify({ runtime, installerSha256: digest }));
    } else {
      await writeFile(join(folder, "linux-runtime.json"), JSON.stringify({
        deb: { runtime, sha256: digest }, appimage: { runtime, sha256: digest, fuseMounts: ["fixture"] },
      }));
    }
    for (const name of list) {
      if (name.endsWith(".sig")) await sign(join(folder, name.slice(0, -4)));
      else await writeFile(join(folder, name), platform + "\n");
    }
  }
  const linux = join(artifacts, "HelloPhotons-linux-x86_64", "bundle");
  const notices = "Notices Ubuntu\n";
  await writeFile(join(linux, "appimage-notices.tar.gz"), notices);
  await writeFile(join(linux, "appimage-inventory.json"), JSON.stringify({
    sha256: createHash("sha256").update("linux-x86_64\n").digest("hex"),
    noticeArchiveSha256: createHash("sha256").update(notices).digest("hex"),
  }));
  const windows = join(artifacts, "HelloPhotons-windows-x86_64", "bundle", "HelloPhotons_0.1.1_x64-setup.exe");
  return { artifacts, destination, linux, windows, stage, sign };
}

test("assemble la version signée et les installeurs des trois systèmes", async t => {
  const { artifacts, destination, stage } = await fixture(t);
  const roadmap = join(artifacts, "roadmap.md");
  await writeFile(roadmap, "# Feuille de route\n\n## Notes de version\n\n### 0.1.1\n\n- Nouvelle version.\n\n### 0.1.0\n\n- Ancienne version.\n\n## Release notes\n\n### 0.1.1\n\n- New release.\n\n### 0.1.0\n\n- Older release.\n");
  const result = await stage(roadmap, "https://example.test/download");
  assert.equal(result.notes, "## English\n\n- New release.\n\n## Français\n\n- Nouvelle version.");
  assert.equal(result.platforms["darwin-aarch64"].signature,
    await readFile(join(destination, "HelloPhotons-0.1.1-darwin-aarch64.app.tar.gz.sig"), "utf8"));
  assert.equal(result.platforms["darwin-aarch64"].url, "https://example.test/download/HelloPhotons-0.1.1-darwin-aarch64.app.tar.gz");
  const staged = await readdir(destination);
  assert.equal(staged.length, 17);
  assert.equal(await readFile(join(destination, "linux-x86_64-appimage-notices.tar.gz"), "utf8"), "Notices Ubuntu\n");
  const page = await readFile(join(destination, "release-notes.md"), "utf8");
  assert.match(page, /## Notes de version\n\n- Nouvelle version\./);
  assert.match(page, /## Release notes\n\n- New release\./);
  const english = await readFile(join(destination, "release-notes.en.md"), "utf8");
  const french = await readFile(join(destination, "release-notes.fr.md"), "utf8");
  assert.match(english, /## Download HelloPhotons/);
  assert.match(french, /## Télécharger HelloPhotons/);
  assert.ok(!english.includes("Nouvelle version"));
  assert.ok(!french.includes("New release"));
  const links = [...page.matchAll(/\]\((https:[^ ]+)\)/g)].map(([, link]) => new URL(link));
  assert.equal(links.length, 12);
  for (const link of links) {
    assert.equal(link.origin, "https://example.test");
    assert.match(link.pathname, /^\/download\/[A-Za-z0-9._-]+$/);
    assert.ok(staged.includes(link.pathname.split("/").at(-1)));
  }
  assert.ok(links.some(link => link.href === result.platforms["windows-x86_64"].url));
  assert.ok(links.some(link => link.href === result.platforms["linux-x86_64"].url));
});

test("refuse de reprendre les notes d’une autre version", async t => {
  const { artifacts, stage } = await fixture(t);
  const roadmap = join(artifacts, "roadmap.md");
  await writeFile(roadmap, "## Notes de version\n\n### 0.1.0\n\n- Ancienne version.\n");
  await assert.rejects(stage(roadmap), /ne contient pas/);
  await writeFile(roadmap, "## Notes de version\n\n### 0.1.1");
  await assert.rejects(stage(roadmap), /ne contient pas/);
});

test("refuse des notes anglaises absentes ou provenant d'une autre version", async t => {
  const { artifacts, destination, stage } = await fixture(t);
  const roadmap = join(artifacts, "roadmap.md");
  const french = "## Notes de version\n\n### 0.1.1\n\n- Nouvelle version.\n";
  for (const english of ["", "\n## Release notes\n\n### 0.1.0\n\n- Older release.\n"]) {
    await writeFile(roadmap, french + english);
    await assert.rejects(stage(roadmap), /0\.1\.1 \(Release notes\)/);
    await assert.rejects(readdir(destination), { code: "ENOENT" });
  }
});

test("refuse de préparer la version sans l’installeur Intel", async t => {
  const { artifacts, destination, stage } = await fixture(t);
  await rm(join(artifacts, "HelloPhotons-darwin-x86_64"), { recursive: true });
  await assert.rejects(stage(), /darwin-x86_64/);
  await assert.rejects(readdir(destination), { code: "ENOENT" });
});

test("interrompt la préparation quand une signature manque", async t => {
  const { artifacts, destination, stage } = await fixture(t);
  await rm(join(artifacts, "HelloPhotons-linux-x86_64", "bundle", "HelloPhotons_0.1.1_amd64.AppImage.sig"));
  await assert.rejects(stage(), /Signature absente/);
  await assert.rejects(readdir(destination), { code: "ENOENT" });
});

test("refuse les notices manquantes ou associées à une autre AppImage", async t => {
  const { destination, linux, sign, stage } = await fixture(t);
  const notices = join(linux, "appimage-notices.tar.gz");
  await writeFile(notices, "Archive différente.");
  await assert.rejects(stage(), /correspondre à l’inventaire/);
  await writeFile(notices, "Notices Ubuntu\n");
  await writeFile(join(linux, "HelloPhotons_0.1.1_amd64.AppImage"), "Autre AppImage.");
  await sign(join(linux, "HelloPhotons_0.1.1_amd64.AppImage"));
  const file = join(linux, "linux-runtime.json");
  const report = JSON.parse(await readFile(file));
  report.appimage.sha256 = createHash("sha256").update("Autre AppImage.").digest("hex");
  await writeFile(file, JSON.stringify(report));
  await assert.rejects(stage(), /correspondre à l’inventaire/);
  await rm(notices);
  await assert.rejects(stage(), /exige un fichier appimage-notices/);
  await assert.rejects(readdir(destination), { code: "ENOENT" });
});

test("refuse un installeur Windows modifié ou signé pour une autre version", async t => {
  const { destination, windows, stage, sign } = await fixture(t);
  await writeFile(windows, "Installeur remplacé.");
  await assert.rejects(stage(), /ne correspond pas au test réussi/);
  const digest = createHash("sha256").update("Installeur remplacé.").digest("hex");
  await writeFile(join(windows, "..", "windows-runtime.json"), JSON.stringify({
    runtime: { passed: true }, installerSha256: digest,
  }));
  await assert.rejects(stage(), /Signature invalide pour windows-x86_64/);
  await sign(windows, "0.1.0");
  await assert.rejects(stage(), /windows-x86_64 ne couvre pas la version 0.1.1/);
  const signature = windows + ".sig";
  const modified = Buffer.from(await readFile(signature, "utf8"), "base64")
    .toString("utf8").replace("version:0.1.0", "version:0.1.1");
  await writeFile(signature, Buffer.from(modified).toString("base64"));
  await assert.rejects(stage(), /Signature invalide pour windows-x86_64/);
  await assert.rejects(readdir(destination), { code: "ENOENT" });
});
