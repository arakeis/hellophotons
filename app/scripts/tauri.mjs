// Les tests Cargo et la compilation de l’interface restent indépendants du réseau.
import { execFileSync, spawnSync } from "node:child_process";
import { createHash } from "node:crypto";
import { chmodSync, copyFileSync, existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";

const archives = {
  "aarch64-apple-darwin": ["macOS%20installer", "macOS_M1", "1cd3cc1905e8db1c1616e1e7ec55ff7e5f30bd3c30df62bda071213617d07ae6"],
  "x86_64-apple-darwin": ["macOS%20installer", "macOS_x86_64", "b3007cd0cff97e345914535d3be8a393888404007c9fd99177ee16c9fc399afe"],
  "x86_64-pc-windows-msvc": ["windows_installer", "win64", "f32931ac4fe0ba34a49aeab5438bec8dc3af791be0ef601f3fa4d6b70bb1c887"],
  "x86_64-unknown-linux-gnu": ["linux_installer", "Linux_amd64", "55d319df0ae60248af8f4e0cbc41fee20b6cb9247ec9f7ed5f07cbc7aa7a5f86"],
};

function prepare(target) {
  if (!Object.hasOwn(archives, target)) throw Error("ASTAP indisponible pour " + target);
  const [folder, platform, hash] = archives[target];
  const dir = "src-tauri/binaries";
  mkdirSync(dir, {recursive: true});
  const archive = join(dir, hash + ".zip");
  const temp = mkdtempSync(join(tmpdir(), "hp-astap-"));
  try {
    const source = existsSync(archive) ? archive : join(temp, "cli.zip");
    if (source !== archive) {
      execFileSync("curl", ["-fsSL", "--proto", "=https", "--retry", "2", "-o", source,
        "https://downloads.sourceforge.net/project/astap-program/" + folder + "/astap_command-line_version_" + platform + ".zip"]);
    }
    if (createHash("sha256").update(readFileSync(source)).digest("hex") !== hash)
      throw Error("Archive ASTAP inattendue. Vérifier la version publiée et son empreinte.");
    if (source !== archive) copyFileSync(source, archive);
    const ext = target.includes("windows") ? ".exe" : "";
    const name = "astap_cli" + ext;
    if (process.platform === "win32") execFileSync("tar", ["-xf", archive, "-C", temp, name]);
    else execFileSync("unzip", ["-q", archive, name, "-d", temp]);
    const binary = join(temp, name);
    chmodSync(binary, 0o755);
    if (process.platform === "darwin") execFileSync("codesign", ["--force", "--sign", "-", binary]);
    copyFileSync(binary, join(dir, "hp-astap-" + target + ext));
  } finally { rmSync(temp, {recursive: true, force: true}); }
}

// Poussières garde Qt et ses modèles dans un programme local séparé.
// Un clone qui ne prépare pas l'éditeur conserve le rejeu Rust des recettes.
function dustBundle(target) {
  const python = process.env.HP_DUST_PYTHON;
  if (python) {
    execFileSync(python, ["-m", "PyInstaller", "--noconfirm", "--distpath", "../../target/hp-dust/dist",
      "--workpath", "../../target/hp-dust/build", "Poussieres.spec", "--", "--editor"],
      {cwd: "../tools/dust-lab", stdio: "inherit"});
  }
  const mac = target.includes("apple-darwin");
  const name = mac ? "Poussieres.app" : "Poussieres";
  const source = "../../target/hp-dust/dist/" + name;
  if (!existsSync(join("src-tauri",source))) {
    console.warn("Éditeur Poussières absent. Voir tools/dust-lab/INTEGRATION.md.");
    return {};
  }
  return mac ? {macOS:{files:{"Helpers/Poussieres.app":source}}} : {resources:{[source]:"Poussieres"}};
}

const args = process.argv.slice(2);
if (["build", "dev"].includes(args[0]) && !args.includes("--help")) {
  const index = args.findIndex(a => a === "--target" || a === "-t");
  const target = index >= 0 ? args[index+1] : execFileSync("rustc", ["-vV"], {encoding:"utf8"}).match(/^host: (.+)$/m)[1].trim();
  prepare(target);
  args.splice(1, 0, "--config", JSON.stringify({bundle:{externalBin:["binaries/hp-astap"], ...dustBundle(target)}}));
}
const result = spawnSync(process.execPath, ["node_modules/@tauri-apps/cli/tauri.js", ...args], {stdio:"inherit"});
process.exitCode = result.status ?? 1;
