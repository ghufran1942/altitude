// Compare two screenshot folders pixel by pixel.
//   node compare.mjs <dirA> <dirB> <diffDir>   exits 1 if any image differs
import fs from "node:fs";
import { PNG } from "pngjs";
import pixelmatch from "pixelmatch";

const [a, b, diffDir] = process.argv.slice(2);
fs.mkdirSync(diffDir, { recursive: true });
let failed = 0;
for (const f of fs.readdirSync(a).filter((x) => x.endsWith(".png")).sort()) {
  if (!fs.existsSync(`${b}/${f}`)) { console.log(`MISSING ${f}`); failed++; continue; }
  const A = PNG.sync.read(fs.readFileSync(`${a}/${f}`));
  const B = PNG.sync.read(fs.readFileSync(`${b}/${f}`));
  if (A.width !== B.width || A.height !== B.height) {
    console.log(`SIZE    ${f}: ${A.width}x${A.height} vs ${B.width}x${B.height}`); failed++; continue;
  }
  const out = new PNG({ width: A.width, height: A.height });
  const n = pixelmatch(A.data, B.data, out.data, A.width, A.height, { threshold: 0.1 });
  if (n) { fs.writeFileSync(`${diffDir}/${f}`, PNG.sync.write(out)); failed++; }
  console.log(`${n ? "DIFF   " : "same   "} ${f}${n ? `: ${n} pixels` : ""}`);
}
process.exit(failed ? 1 : 0);
