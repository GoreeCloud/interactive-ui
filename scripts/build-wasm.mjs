// Build the core for WebAssembly and place it in the TypeScript package.
import { spawnSync } from "node:child_process";
import { copyFileSync, mkdirSync, readFileSync, statSync } from "node:fs";
import { fileURLToPath } from "node:url";

const root = fileURLToPath(new URL("..", import.meta.url));
const target = "wasm32-unknown-unknown";
const toolchain = process.env.RUST_TOOLCHAIN ? [`+${process.env.RUST_TOOLCHAIN}`] : [];
const built = spawnSync(
  "cargo",
  [...toolchain, "build", "-p", "interactive-ui-bridge", "--profile", "wasm", "--locked", "--target", target],
  { cwd: root, stdio: "inherit" },
);
if (built.status !== 0) {
  console.error(`Building failed. Is the target installed? rustup target add ${target}`);
  process.exit(1);
}
const from = `${root}target/${target}/wasm/interactive_ui_bridge.wasm`;
const to = `${root}packages/typescript/dist/interactive-ui.wasm`;

// The module must be self-contained: an import would mean that it depends on
// something the host has to provide, such as a clock or the network.
const imports = WebAssembly.Module.imports(new WebAssembly.Module(readFileSync(from)));
if (imports.length > 0) {
  console.error("Unexpected imports:", imports);
  process.exit(1);
}
mkdirSync(`${root}packages/typescript/dist`, { recursive: true });
copyFileSync(from, to);
console.log(`interactive-ui.wasm: ${(statSync(to).size / 1024).toFixed(0)} KiB, no imports`);
