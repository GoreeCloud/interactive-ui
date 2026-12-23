// Bundle the example into dist/ as plain static files.
import { build } from "esbuild";
import { copyFileSync, cpSync, mkdirSync, readdirSync, rmSync } from "node:fs";
import { createRequire } from "node:module";
import { fileURLToPath } from "node:url";

const here = fileURLToPath(new URL(".", import.meta.url));
const require = createRequire(import.meta.url);
const dist = `${here}dist/`;
rmSync(dist, { recursive: true, force: true });
mkdirSync(`${dist}samples`, { recursive: true });

await build({
  entryPoints: [`${here}src/main.tsx`],
  bundle: true,
  format: "esm",
  target: "es2022",
  minify: true,
  define: { "process.env.NODE_ENV": '"production"' },
  outfile: `${dist}main.js`,
  logLevel: "info",
});
copyFileSync(`${here}src/index.html`, `${dist}index.html`);
copyFileSync(`${here}src/icon.svg`, `${dist}icon.svg`);
copyFileSync(`${here}src/app.css`, `${dist}app.css`);
copyFileSync(require.resolve("@goreecloud/interactive-ui/interactive-ui.wasm"), `${dist}interactive-ui.wasm`);
copyFileSync(require.resolve("@goreecloud/interactive-ui-react/styles.css"), `${dist}interactive-ui.css`);
copyFileSync(require.resolve("@goreecloud/ui/tokens.css"), `${dist}gc-tokens.css`);
copyFileSync(require.resolve("@goreecloud/ui/components.css"), `${dist}gc-components.css`);
for (const from of ["../../conformance/valid/", "samples/"]) {
  for (const file of readdirSync(`${here}${from}`).filter((f) => f.endsWith(".iui"))) {
    cpSync(`${here}${from}${file}`, `${dist}samples/${file}`);
  }
}
