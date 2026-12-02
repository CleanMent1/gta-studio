// Release build: compiles the MCP server, places it as a Tauri sidecar and builds the
// installers with it, so the setup installs gta-studio-mcp.exe next to gta-studio.exe.
// Usage: npm run release
import { execSync } from "node:child_process";
import fs from "node:fs";
import path from "node:path";

const root = path.resolve(import.meta.dirname, "..");
const run = (cmd) => execSync(cmd, { cwd: root, stdio: "inherit" });

run("cargo build -p gta-mcp --release");

const triple = execSync("rustc -vV", { encoding: "utf8" })
  .split("\n")
  .find((l) => l.startsWith("host:"))
  ?.slice(5)
  .trim();
if (!triple) throw new Error("Could not read the Rust host target from `rustc -vV`.");

const ext = process.platform === "win32" ? ".exe" : "";
const src = path.join(root, "target", "release", `gta-studio-mcp${ext}`);
const binDir = path.join(root, "src-tauri", "binaries");
fs.mkdirSync(binDir, { recursive: true });
fs.copyFileSync(src, path.join(binDir, `gta-studio-mcp-${triple}${ext}`));

run("npx tauri build --config src-tauri/tauri.release.conf.json");
