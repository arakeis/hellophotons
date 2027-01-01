// Les quatre archives d’origine sont conservées dans les sources du projet.
import { execFileSync } from "node:child_process";
import { createHash } from "node:crypto";
import { chmodSync, copyFileSync, mkdirSync, mkdtempSync, readFileSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { fileURLToPath } from "node:url";

const vendor = fileURLToPath(new URL("../vendor/astap/", import.meta.url));
export const manifest = JSON.parse(readFileSync(join(vendor, "manifest.json"), "utf8"));

function verify(path, expected) {
  const bytes = readFileSync(path);
  if (createHash("sha256").update(bytes).digest("hex") !== expected)
    throw Error("Empreinte ASTAP inattendue pour " + path);
  return bytes;
}

export function prepare(target, dir = "src-tauri/binaries") {
  if (!Object.hasOwn(manifest.targets, target)) throw Error("ASTAP indisponible pour " + target);
  const { sha256, binarySha256 } = manifest.targets[target];
  const archive = join(vendor, manifest.version, target + ".zip");
  verify(archive, sha256);
  const temp = mkdtempSync(join(tmpdir(), "hp-astap-"));
  try {
    const ext = target.includes("windows") ? ".exe" : "";
    const name = "astap_cli" + ext;
    if (process.platform === "win32") execFileSync("tar", ["-xf", archive, "-C", temp, name]);
    else execFileSync("unzip", ["-q", archive, name, "-d", temp]);
    const binary = join(temp, name);
    if (!verify(binary, binarySha256).includes(manifest.version))
      throw Error("Version ASTAP inattendue pour " + target);
    chmodSync(binary, 0o755);
    if (process.platform === "darwin" && target.endsWith("-darwin"))
      execFileSync("codesign", ["--force", "--sign", "-", binary]);
    mkdirSync(dir, { recursive: true });
    copyFileSync(binary, join(dir, "hp-astap-" + target + ext));
  } finally {
    rmSync(temp, { recursive: true, force: true });
  }
}
