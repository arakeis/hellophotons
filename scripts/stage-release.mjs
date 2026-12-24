import { execFile } from "node:child_process";
import { createHash } from "node:crypto";
import { createReadStream } from "node:fs";
import { copyFile, mkdtemp, mkdir, readFile, readdir, rm, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { pathToFileURL } from "node:url";
import { promisify } from "node:util";

const run = promisify(execFile);

const packages = {
  darwin: { update: ".app.tar.gz", installers: [".dmg"] },
  linux: { update: ".AppImage", installers: [".deb"] },
  windows: { update: ".exe", installers: [] },
};
const releasePlatforms = ["darwin-aarch64", "darwin-x86_64", "linux-x86_64", "windows-x86_64"];
const downloads = [
  ["macOS · Apple Silicon (M1 et suivants)", "macOS · Apple Silicon (M1 and later)", "darwin-aarch64", ".dmg"],
  ["macOS · Intel", "macOS · Intel", "darwin-x86_64", ".dmg"],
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
  const directories = await readdir(artifacts, { withFileTypes: true });
  const copies = [];
  const platforms = {};
  for (const dir of directories.sort((a, b) => a.name.localeCompare(b.name))) {
    const match = dir.name.match(/^HelloPhotons-(darwin|windows|linux)-(aarch64|x86_64)$/);
    if (!dir.isDirectory() || !match) continue;
    const [, system, arch] = match;
    const platform = `${system}-${arch}`;
    const source = join(artifacts, dir.name);
    const entries = await readdir(source, { withFileTypes: true, recursive: true });
    const files = entries.filter(entry => entry.isFile());
    const packageTypes = packages[system];
    const updater = files.filter(entry => entry.name.endsWith(packageTypes.update));
    if (updater.length !== 1) throw new Error(`${platform} doit fournir exactement un fichier de mise à jour.`);
    const artifact = updater[0];
    const packagePath = join(artifact.parentPath, artifact.name);
    const signaturePath = `${packagePath}.sig`;
    if (!files.some(entry => join(entry.parentPath, entry.name) === signaturePath)) {
      throw new Error(`Signature absente pour ${platform}.`);
    }
    const signature = (await readFile(signaturePath, "utf8")).trim();
    if (!signature) throw new Error(`Signature vide pour ${platform}.`);
    await verifyUpdater(packagePath, signature, publicKey, version, platform);

    const filename = releaseFilename(version, platform, packageTypes.update);
    platforms[platform] = { signature, url: new URL(encodeURIComponent(filename), root).href };
    copies.push([packagePath, filename], [signaturePath, `${filename}.sig`]);
    if (platform === "linux-x86_64") copies.push(...await linuxNotices(files, packagePath));
    for (const extension of packageTypes.installers) {
      const installer = files.filter(entry => entry.name.endsWith(extension));
      if (installer.length !== 1) throw new Error(`${platform} doit fournir exactement un fichier ${extension}.`);
      copies.push([join(installer[0].parentPath, installer[0].name), releaseFilename(version, platform, extension)]);
    }
  }
  const missing = releasePlatforms.filter(platform => !platforms[platform]);
  if (missing.length) {
    throw new Error(`Artefacts requis pour ${missing.join(", ")}.`);
  }

  await mkdir(output);
  await Promise.all(copies.map(([source, name]) => copyFile(source, join(output, name))));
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

export function releaseNotes(roadmap, version, heading) {
  const section = roadmap.split(new RegExp(`^## ${heading}\\s*$`, "m"))[1]?.split(/^## /m)[0] ?? "";
  const releases = section.split(/^### /m).slice(1);
  const entry = releases.find(text => text.split(/\r?\n/, 1)[0].trim() === version);
  const notes = entry?.split(/\r?\n/).slice(1).join("\n").trim();
  if (!notes) throw new Error(`La feuille de route ne contient pas les notes de la version ${version} (${heading}).`);
  return notes;
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  await stageRelease(...process.argv.slice(2));
}
