import { execFileSync, spawnSync } from "node:child_process";
import { prepare } from "./astap.mjs";

const args = process.argv.slice(2);
if (["build", "dev"].includes(args[0]) && !args.includes("--help")) {
  const index = args.findIndex(a => a === "--target" || a === "-t");
  const target = index >= 0 ? args[index+1] : execFileSync("rustc", ["-vV"], {encoding:"utf8"}).match(/^host: (.+)$/m)[1].trim();
  prepare(target);
  args.splice(1, 0, "--config", JSON.stringify({bundle:{externalBin:["binaries/hp-astap"]}}));
}
const result = spawnSync(process.execPath, ["node_modules/@tauri-apps/cli/tauri.js", ...args], {stdio:"inherit"});
process.exitCode = result.status ?? 1;
