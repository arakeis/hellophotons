import { execFileSync } from "node:child_process";
import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";

const root = fileURLToPath(new URL("../", import.meta.url));
const cargo = fileURLToPath(new URL("../Cargo.toml", import.meta.url));
const npmLock = new URL("./package-lock.json", import.meta.url);
const targets = [
  "aarch64-apple-darwin",
  "x86_64-apple-darwin",
  "x86_64-pc-windows-msvc",
  "x86_64-unknown-linux-gnu",
];
const filename = "dependency-credits.json";

function rustDependencies(metadata) {
  const packages = new Map(metadata.packages.map(pkg => [pkg.id, pkg]));
  const nodes = new Map(metadata.resolve.nodes.map(node => [node.id, node]));
  const app = metadata.workspace_members.find(id => packages.get(id).name === "hellophotons");
  const pending = [app];
  const visited = new Set();
  const dependencies = [];
  while (pending.length) {
    const id = pending.pop();
    if (visited.has(id)) continue;
    visited.add(id);
    const pkg = packages.get(id);
    if (pkg.source) {
      dependencies.push({ name: pkg.name, version: pkg.version, license: pkg.license, ecosystem: "Rust" });
    }
    for (const dep of nodes.get(id).deps) {
      if (dep.dep_kinds.some(kind => kind.kind === null)) pending.push(dep.pkg);
    }
  }
  return dependencies;
}

export function dependencyCredits() {
  const credits = new Map();
  for (const target of targets) {
    const metadata = JSON.parse(execFileSync("cargo", [
      "metadata", "--locked", "--format-version", "1", "--manifest-path", cargo,
      "--filter-platform", target, "--features", "tauri/custom-protocol",
    ], { cwd: root, encoding: "utf8", maxBuffer: 8 * 1024 * 1024 }));
    for (const item of rustDependencies(metadata)) {
      credits.set(`Rust/${item.name}/${item.version}`, item);
    }
  }
  const { packages } = JSON.parse(readFileSync(npmLock, "utf8"));
  for (const [path, pkg] of Object.entries(packages)) {
    if (!path || pkg.dev) continue;
    const name = path.split("node_modules/").at(-1);
    credits.set(`npm/${name}/${pkg.version}`, {
      name, version: pkg.version, license: pkg.license ?? null, ecosystem: "npm",
    });
  }
  // Calcul adapté dans hp-dust-detect. Cargo ne le connaît pas et la licence demande son texte.
  credits.set("SciPy", {
    name: "SciPy", version: "1.14.1", license: "BSD-3-Clause", ecosystem: "least_squares",
    notice: readFileSync(new URL("../crates/hp-dust-detect/LICENSE-SCIPY.txt", import.meta.url), "utf8"),
  });
  return [...credits.values()].sort((a, b) => a.name.localeCompare(b.name, "en")
    || a.version.localeCompare(b.version, "en") || a.ecosystem.localeCompare(b.ecosystem, "en"));
}

export function dependencyCreditsPlugin() {
  return {
    name: "hellophotons-credits",
    generateBundle() {
      this.emitFile({ type: "asset", fileName: filename, source: JSON.stringify(dependencyCredits()) });
    },
    configureServer(server) {
      server.middlewares.use(`/${filename}`, (_request, response, next) => {
        try {
          const json = JSON.stringify(dependencyCredits());
          response.setHeader("Content-Type", "application/json; charset=utf-8");
          response.end(json);
        } catch (error) {
          next(error);
        }
      });
    },
  };
}
