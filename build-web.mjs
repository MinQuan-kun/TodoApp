import { build } from "esbuild";
import { resolve } from "node:path";
// Resolve React from one installation even when desktop dependencies are installed locally.
await build({
  entryPoints: ["desktop/src/productivity/web.tsx"],
  outdir: "public/productivity",
  bundle: true,
  format: "esm",
  jsx: "automatic",
  minify: true,
  loader: { ".woff2": "file", ".woff": "file" },
  external: ["/img/*"],
  alias: Object.fromEntries(
    ["react", "react-dom", "lucide-react", "@fontsource/be-vietnam-pro"].map(
      (pkg) => [pkg, resolve("node_modules", pkg)],
    ),
  ),
});
