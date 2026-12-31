import { execFile } from "node:child_process";
import { createHash } from "node:crypto";
import { createReadStream } from "node:fs";
import { copyFile, mkdtemp, mkdir, readFile, readdir, rm, stat, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { pathToFileURL } from "node:url";
import { promisify } from "node:util";

const run = promisify(execFile);

const minimum = JSON.parse(await readFile(new URL("../app/src-tauri/tauri.conf.json", import.meta.url))).bundle.macOS.minimumSystemVersion;
const updates = { darwin: ".app.tar.gz", linux: ".AppImage", windows: ".exe" };
const releasePlatforms = ["darwin-aarch64", "darwin-x86_64", "linux-x86_64", "windows-x86_64"];
const downloads = [
  [`macOS ${minimum}+ · Apple Silicon (M1 et suivants)`, `macOS ${minimum}+ · Apple Silicon (M1 and later)`, "darwin-aarch64", ".dmg"],
  [`macOS ${minimum}+ · Intel`, `macOS ${minimum}+ · Intel`, "darwin-x86_64", ".dmg"],
  ["Windows · x64", "Windows · x64", "windows-x86_64", ".exe"],
  ["Linux · x86-64", "Linux · x86-64", "linux-x86_64", ".AppImage"],
  ["Debian et Ubuntu · x86-64", "Debian and Ubuntu · x86-64", "linux-x86_64", ".deb"],
];

function releaseFilename(version, platform, extension) {
  return `HelloPhotons-${version}-${platform}${extension}`;
}

export function releasePage(root, version, notes, language) {
  const en = language === "en";
  const rows = downloads.map(([fr, english, platform, extension]) => {
    const name = releaseFilename(version, platform, extension);
    return `| ${en ? english : fr} | [${extension.slice(1)}](${new URL(name, root).href}) |`;
  });
  const notices = new URL("linux-x86_64-appimage-notices.tar.gz", root).href;
  return [
    en ? "## Download HelloPhotons" : "## Télécharger HelloPhotons", "",
    en ? "| System | File |" : "| Système | Fichier |",
    "| --- | --- |",
    ...rows, "",
    en ? "On Linux, in-app updates are available for the AppImage. For a DEB installation, use your package manager."
      : "Sur Linux, la mise à jour intégrée est disponible avec l’AppImage. Pour une installation DEB, passe par le gestionnaire de paquets.", "",
    `[${en ? "AppImage notices and licence texts" : "Notices et textes de licence de l’AppImage"}](${notices})`, "",
    ...(notes ? [en ? "## Release notes" : "## Notes de version", "", notes, ""] : []),
  ].join("\n");
}

async function sha256(path) {
  const hash = createHash("sha256");
  for await (const chunk of createReadStream(path)) hash.update(chunk);
  return hash.digest("hex");
}

async function copyPackage(source, destination, expected) {
  await copyFile(source, destination);
  if (expected && await sha256(destination) !== expected) {
    throw Error(`Copie différente du fichier testé : ${destination}.`);
  }
}

async function verifyUpdater(path, signature, publicKey, version, platform) {
  const temp = await mkdtemp(join(tmpdir(), "hellophotons-minisign-"));
  const keyFile = join(temp, "updater.pub");
  const signatureFile = join(temp, "updater.minisig");
  try {
    await Promise.all([
      writeFile(keyFile, Buffer.from(publicKey, "base64")),
      writeFile(signatureFile, Buffer.from(signature, "base64")),
    ]);
    let comment;
    try {
      ({ stdout: comment } = await run("minisign", ["-VQ", "-m", path, "-p", keyFile, "-x", signatureFile]));
    } catch (error) {
      if (error.code === "ENOENT") throw new Error("Minisign est requis pour vérifier les fichiers de mise à jour.");
      throw new Error(`Signature invalide pour ${platform}.`, { cause: error });
    }
    const signedVersion = comment.trimEnd().split("\t").find(field => field.startsWith("version:"))?.slice(8);
    if (signedVersion?.replace(/^v/, "") !== version) {
      throw new Error(`La signature de ${platform} ne couvre pas la version ${version}.`);
    }
  } finally {
    await rm(temp, { recursive: true, force: true });
  }
}

async function linuxNotices(files, appimage) {
  const filenames = ["appimage-inventory.json", "appimage-notices.tar.gz"];
  const paths = filenames.map(name => {
    const matches = files.filter(entry => entry.name === name);
    if (matches.length !== 1) throw new Error(`La diffusion Linux exige un fichier ${name}.`);
    return join(matches[0].parentPath, name);
  });
  const [inventory, imageHash, noticesHash] = await Promise.all([
    readFile(paths[0], "utf8").then(JSON.parse),
    sha256(appimage),
    sha256(paths[1]),
  ]);
  if (inventory.sha256 !== imageHash || inventory.noticeArchiveSha256 !== noticesHash) {
    throw new Error("L’AppImage et l’archive des notices doivent correspondre à l’inventaire Linux.");
  }
  return paths.map((path, i) => [path, `linux-x86_64-${filenames[i]}`]);
}

/** Prépare des fichiers publiables à partir des artefacts signés de la matrice. */
export async function stageRelease(version, base, artifacts, output, roadmap, publicKey = process.env.HP_UPDATE_PUBKEY) {
  if (!/^\d+\.\d+\.\d+(?:-[0-9A-Za-z.-]+)?$/.test(version)) {
    throw new Error("Indique la version utilisée pour signer les artefacts.");
  }
  if (!publicKey?.trim()) throw new Error("La clé publique de mise à jour est requise.");
  const root = new URL(base);
  if (root.protocol !== "https:" || root.username || root.password || root.search || root.hash) {
    throw new Error("Indique une adresse HTTPS de téléchargement sans identifiants, paramètres ni fragment.");
  }
  if (!root.pathname.endsWith("/")) root.pathname += "/";
  const sourceNotes = roadmap ? await readFile(roadmap, "utf8") : undefined;
  const notesFr = sourceNotes === undefined ? undefined : releaseNotes(sourceNotes, version, "Notes de version");
  const notesEn = sourceNotes === undefined ? undefined : releaseNotes(sourceNotes, version, "Release notes");
  // Le manifeste Tauri garde son champ notes unique et son schéma historique.
  const notes = notesFr && notesEn ? `## English\n\n${notesEn}\n\n## Français\n\n${notesFr}` : undefined;
  const { copies, platforms } = await collectPackages(version, artifacts, { root, publicKey });
  await mkdir(output);
  await Promise.all(copies.map(([source, name, digest]) => copyPackage(source, join(output, name), digest)));
  const manifest = { version, ...(notes ? { notes } : {}), platforms };
  const englishPage = releasePage(root, version, notesEn, "en");
  const frenchPage = releasePage(root, version, notesFr, "fr");
  await Promise.all([
    writeFile(join(output, "latest.json"), JSON.stringify(manifest, null, 2) + "\n"),
    writeFile(join(output, "release-notes.md"), englishPage + "\n---\n\n" + frenchPage),
    writeFile(join(output, "release-notes.en.md"), englishPage),
    writeFile(join(output, "release-notes.fr.md"), frenchPage),
  ]);
  return manifest;
}

async function collectPackages(version, artifacts, signed) {
  const directories = await readdir(artifacts, { withFileTypes: true });
  const copies = [];
  const platforms = {};
  const macTeams = new Set();
  const names = {
    ".exe": `HelloPhotons_${version}_x64-setup.exe`,
    ".AppImage": `HelloPhotons_${version}_amd64.AppImage`,
    ".deb": `HelloPhotons_${version}_amd64.deb`,
    ".dmg": "HelloPhotons.dmg",
    ".app.tar.gz": "HelloPhotons.app.tar.gz",
  };
  for (const dir of directories.sort((a, b) => a.name.localeCompare(b.name))) {
    if (!dir.name.startsWith("HelloPhotons-")) continue;
    const platform = dir.name.slice("HelloPhotons-".length);
    if (!dir.isDirectory() || !releasePlatforms.includes(platform)) throw Error(`Cible inattendue : ${dir.name}.`);
    const [system, arch] = platform.split("-");
    const source = join(artifacts, dir.name);
    const entries = await readdir(source, { withFileTypes: true, recursive: true });
    if (entries.some(e => !e.isDirectory() && !e.isFile())) throw Error(`Lien ou fichier spécial dans ${platform}.`);
    const files = entries.filter(entry => entry.isFile());
    const one = suffix => {
      const matches = files.filter(e => e.name.endsWith(suffix));
      if (matches.length !== 1 || matches[0].name !== (names[suffix] ?? suffix)) {
        throw Error(`${platform} doit fournir exactement un fichier ${names[suffix] ?? suffix}.`);
      }
      return join(matches[0].parentPath, matches[0].name);
    };
    const report = JSON.parse((await readFile(one(`${system === "darwin" ? "macos" : system}-runtime.json`), "utf8")).replace(/^\uFEFF/, ""));
    const checked = async (extension, digest, runtime) => {
      const path = one(extension);
      if (runtime?.passed !== true || !(await stat(path)).size || await sha256(path) !== digest) {
        throw Error(`Le fichier ${platform} ${extension} ne correspond pas au test réussi.`);
      }
      copies.push([path, releaseFilename(version, platform, extension), digest]);
      return path;
    };
    let packagePath;
    if (system === "darwin") {
      const expected = arch === "aarch64" ? "arm64" : "x86_64";
      if (report.architecture !== expected || report.rosetta !== false || report.version !== version
          || report.minimumSystemVersion !== minimum || Boolean(report.distribution) !== Boolean(signed)) {
        throw Error(`Architecture, version ou mode de test incorrect pour ${platform}.`);
      }
      await checked(".dmg", report.dmgSha256, report.runtime);
      if (signed) {
        const d = report.distribution;
        if (d.hardenedRuntime !== true || d.notarized !== true || !/^[A-Z0-9]{10}$/.test(d.team)
            || ![d.appCodeDirectoryHash, d.astapCodeDirectoryHash].every(hash => /^[a-f0-9]{40}$/.test(hash))) {
          throw Error(`Contrôle Developer ID incomplet pour ${platform}.`);
        }
        macTeams.add(d.team);
        if (macTeams.size > 1) throw Error("Les deux DMG doivent provenir de la même équipe Apple.");
        packagePath = await checked(".app.tar.gz", d.updaterSha256, report.runtime);
      }
    } else if (system === "linux") {
      if (!report.appimage?.fuseMounts?.length) throw Error("Montage FUSE absent.");
      await checked(".deb", report.deb.sha256, report.deb.runtime);
      packagePath = await checked(".AppImage", report.appimage.sha256, report.appimage.runtime);
      copies.push(...await linuxNotices(files, packagePath));
    } else {
      packagePath = await checked(".exe", report.installerSha256, report.runtime);
    }
    platforms[platform] = true;
    if (!signed) {
      if (files.some(e => e.name.endsWith(".sig") || e.name.endsWith(".app.tar.gz"))) {
        throw Error(`Fichiers signés inattendus pour l’alpha ${platform}.`);
      }
      continue;
    }
    const signaturePath = `${packagePath}.sig`;
    const signatures = files.filter(e => e.name.endsWith(".sig"));
    if (signatures.length !== 1 || join(signatures[0].parentPath, signatures[0].name) !== signaturePath) {
      throw new Error(`Signature absente ou ambiguë pour ${platform}.`);
    }
    const signature = (await readFile(signaturePath, "utf8")).trim();
    if (!signature) throw new Error(`Signature vide pour ${platform}.`);
    await verifyUpdater(packagePath, signature, signed.publicKey, version, platform);
    const filename = releaseFilename(version, platform, updates[system]);
    platforms[platform] = { signature, url: new URL(encodeURIComponent(filename), signed.root).href };
    copies.push([signaturePath, `${filename}.sig`]);
  }
  const missing = releasePlatforms.filter(platform => !platforms[platform]);
  if (missing.length) {
    throw new Error(`Artefacts requis pour ${missing.join(", ")}.`);
  }

  return { copies, platforms };
}

export async function stageAlpha(version, date, artifacts, output) {
  if (!/^\d+\.\d+\.\d+$/.test(version) || !/^\d{8}$/.test(date)) throw Error("Version ou date alpha invalide.");
  const { copies } = await collectPackages(version, artifacts);
  const suffix = {
    "darwin-aarch64.dmg": "macos-arm64.dmg", "darwin-x86_64.dmg": "macos-x64.dmg",
    "linux-x86_64.deb": "linux-x64.deb", "linux-x86_64.AppImage": "linux-x64.AppImage",
    "windows-x86_64.exe": "windows-x64-setup.exe",
  };
  await mkdir(output);
  for (const [source, name, digest] of copies) {
    const target = suffix[name.slice(`HelloPhotons-${version}-`.length)];
    const file = target ? `HelloPhotons-${version}-alpha-${date}-${target}` : name;
    await copyPackage(source, join(output, file), digest);
  }
}

export async function checksums(output) {
  const sums = [];
  for (const name of (await readdir(output)).sort()) {
    if (!/^[a-zA-Z0-9._-]+$/.test(name) || name === "SHA256SUMS.txt") throw Error(`Fichier inattendu : ${name}.`);
    sums.push(`${await sha256(join(output, name))}  ${name}\n`);
  }
  await writeFile(join(output, "SHA256SUMS.txt"), sums.join(""), {flag:"wx"});
}

export function releaseNotes(roadmap, version, heading) {
  const section = roadmap.split(new RegExp(`^## ${heading}\\s*$`, "m"))[1]?.split(/^## /m)[0] ?? "";
  const releases = section.split(/^### /m).slice(1);
  const entry = releases.find(text => text.split(/\r?\n/, 1)[0].trim() === version);
  const notes = entry?.split(/\r?\n/).slice(1).join("\n").trim();
  if (!notes) throw new Error(`La feuille de route ne contient pas les notes de la version ${version} (${heading}).`);
  return notes;
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  const [mode, ...args] = process.argv.slice(2);
  if (mode === "--alpha") await stageAlpha(...args);
  else if (mode === "--checksums") await checksums(...args);
  else await stageRelease(mode, ...args);
}
