import { readFileSync, existsSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { describe, expect, it } from "vitest";

/* Architecture tests (guardrails G-09, G-10; standards ST-11, ST-12, ST-37).
   They read source files as text; they import no module under test. */

const dir = dirname(fileURLToPath(import.meta.url));

const PURE_MODULES = ["splits.js", "groups.js", "allocations.js"];

const FORBIDDEN = [
  "fetch(", "localStorage", "Date.now(", "new Date()", "Math.random(", "import.meta", "console.",
];

const read = (name) => readFileSync(join(dir, name), "utf8");

/** Remove block and line comments so prose does not trigger a rule. */
const stripComments = (src) => src.replace(/\/\*[\s\S]*?\*\//g, "").replace(/(^|[^:"'`])\/\/.*$/gm, "$1");

/** Module specifiers of static imports, re-exports and dynamic imports. */
export function importSpecifiers(src) {
  const statics = [...src.matchAll(/\bimport\s*(?:[^"'();]*?\bfrom\s*)?["']([^"']+)["']/g)]
    .map((m) => m[1]);
  const reexports = [...src.matchAll(/\bexport\s+(?:\*|\{[^}]*\})\s*from\s*["']([^"']+)["']/g)]
    .map((m) => m[1]);
  const dynamics = [...src.matchAll(/\bimport\s*\(\s*([^)]*)\)/g)]
    .map((m) => m[1].trim())
    .map((spec) => spec.replace(/^(["'`])(.*)\1$/, "$2"));
  return [...statics, ...reexports, ...dynamics];
}

/** Names exported by a module: declarations and `export { a, b as c }`. */
export function exportNames(src) {
  const code = stripComments(src);
  const declared = [...code.matchAll(/^export\s+(?:async\s+)?(?:function\*?|const|let|var|class)\s+([A-Za-z_$][\w$]*)/gm)]
    .map((m) => m[1]);
  const listed = [...code.matchAll(/^export\s*\{([^}]*)\}/gm)]
    .flatMap((m) => m[1].split(","))
    .map((part) => part.trim().split(/\s+as\s+/).pop())
    .filter((name) => name);
  const names = new Set([...declared, ...listed]);
  if (/^export\s+default\b/m.test(code)) names.add("default");
  return names;
}

/** Rule violations of one pure module source. */
export function pureViolations(src) {
  const code = stripComments(src);
  const forbidden = FORBIDDEN
    .filter((word) => code.includes(word))
    .map((word) => `forbidden: ${word}`);
  const outside = importSpecifiers(code)
    .filter((spec) => !spec.startsWith("./"))
    .map((spec) => `non-relative import: ${spec}`);
  const out = [...forbidden, ...outside];
  if (/^(?:export\s+)?(?:let|var)\s/m.test(code)) out.push("top-level let or var");
  return out;
}

describe("pure modules (G-09)", () => {
  it.each(PURE_MODULES)("%s has no I/O, clock, randomness, outside imports or mutable globals", (name) => {
    if (!existsSync(join(dir, name))) return;
    expect(pureViolations(read(name))).toEqual([]);
  });

  it("the scan detects each violation kind", () => {
    const bad = [
      'import { x } from "../../api.js";',
      "let counter = 0;",
      "export const t = Date.now();",
      "const r = Math.random();",
      "await fetch(url);",
    ].join("\n");
    expect(pureViolations(bad)).toEqual([
      "forbidden: fetch(",
      "forbidden: Date.now(",
      "forbidden: Math.random(",
      "non-relative import: ../../api.js",
      "top-level let or var",
    ]);
    expect(pureViolations('import { y } from "./money.js";\nexport const f = (a) => a;')).toEqual([]);
    expect(pureViolations('export const f = () => import("./x.js");')).toEqual([]);
    expect(pureViolations('export const f = () => import("../x.js");')).toEqual(["non-relative import: ../x.js"]);
  });
});

describe("store mirror (G-10)", () => {
  const EXTRA = ["seedSampleBudget", "clearLocalBudget"];

  it("localBudgetStore.js exports every budgetStore.js export", () => {
    const remote = exportNames(read("budgetStore.js"));
    const local = exportNames(read("localBudgetStore.js"));
    expect([...remote].filter((n) => !local.has(n))).toEqual([]);
  });

  it("localBudgetStore.js has no export beyond seedSampleBudget and clearLocalBudget", () => {
    const remote = exportNames(read("budgetStore.js"));
    const local = exportNames(read("localBudgetStore.js"));
    expect([...local].filter((n) => !remote.has(n)).sort()).toEqual([...EXTRA].sort());
  });
});
