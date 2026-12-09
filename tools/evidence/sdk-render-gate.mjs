// tools/evidence/sdk-render-gate.mjs — gate SDK-DX v2 §5: os examples
// `minimal` (preset) e `from-scratch` (zero prontos) RENDERIZAM de verdade
// (react-dom/server sobre o MockDesktop), não só compilam.
//
// Uso: node tools/evidence/sdk-render-gate.mjs
// JSX é transpilado on-the-fly por esbuild (devDep dos examples) via
// module.registerHooks; o SDK roda da fonte TS (type stripping do Node).
import { readFileSync } from "node:fs";
import { createRequire } from "node:module";
import { registerHooks } from "node:module";
import { pathToFileURL } from "node:url";
import assert from "node:assert/strict";
import path from "node:path";

const root = path.resolve(import.meta.dirname, "../..");

// Cópia ÚNICA de React: a do packages/react (a mesma que o SDK usa). Sem isto
// o gate Node teria duas cópias (examples vs pacote) e "invalid hook call".
const sdkRequire = createRequire(path.join(root, "packages/react/package.json"));
const reactAliases = new Map(
  ["react", "react-dom", "react-dom/server", "react/jsx-runtime"].map((spec) => [
    spec,
    pathToFileURL(sdkRequire.resolve(spec)).href,
  ]),
);

registerHooks({
  resolve(specifier, context, nextResolve) {
    const alias = reactAliases.get(specifier);
    if (alias) return { url: alias, shortCircuit: true };
    return nextResolve(specifier, context);
  },
  load(url, context, nextLoad) {
    if (url.endsWith(".jsx")) {
      const file = new URL(url).pathname;
      const require = createRequire(path.join(root, "examples/minimal/package.json"));
      const { transformSync } = require("esbuild");
      const out = transformSync(readFileSync(file, "utf8"), {
        loader: "jsx",
        jsx: "automatic",
        format: "esm",
        target: "es2022",
      });
      return { format: "module", source: out.code, shortCircuit: true };
    }
    return nextLoad(url, context);
  },
});

async function renderExample(name) {
  const dir = path.join(root, "examples", name);
  const React = sdkRequire("react");
  const { renderToString } = sdkRequire("react-dom/server");
  const mod = await import(pathToFileURL(path.join(dir, "src/MockApp.jsx")).href);
  return renderToString(React.createElement(mod.default));
}

const minimal = await renderExample("minimal");
assert.match(minimal, /data-window-frame="w1"/, "minimal: moldura pronta renderizou");
assert.match(minimal, /data-shellkit-external-image="w1"/, "minimal: superfície renderizou");
assert.match(minimal, /data-shellkit-dock/, "minimal: dock renderizou");
console.log("[sdk-render] minimal OK (preset com componentes prontos)");

const scratch = await renderExample("from-scratch");
assert.match(scratch, /data-shellkit-external-image="w1"/, "from-scratch: canvas próprio renderizou");
assert.doesNotMatch(scratch, /data-window-frame/, "from-scratch: nenhum componente pronto");
assert.doesNotMatch(scratch, /data-shellkit-dock/, "from-scratch: nenhum componente pronto");
assert.match(scratch, /apps/, "from-scratch: barra própria renderizou");
console.log("[sdk-render] from-scratch OK (zero componentes prontos)");
console.log("sdk-render-gate: VERDE");