// The size of the package (H.7, a benchmark with a target of 6 kB for the signal and machine core): the sources without
// comments and types, compressed. No minifier is used, so this is more than what a page downloads.

import { readFileSync, readdirSync } from "node:fs";
import { gzipSync } from "node:zlib";
import ts from "typescript";

const src = new URL("../../src/", import.meta.url);
const options = { target: ts.ScriptTarget.ES2022, module: ts.ModuleKind.ES2022, removeComments: true };
const text = (f: string): string => ts.transpileModule(readFileSync(new URL(f, src), "utf8"), { compilerOptions: options }).outputText;
const size = (files: readonly string[]): string => `${(gzipSync(files.map(text).join(""), { level: 9 }).length / 1000).toFixed(2)} kB`;

const all = readdirSync(src).filter((f) => f !== "testing.ts" && f !== "index.ts");
for (const f of all) console.log(`${f.padEnd(14)} ${size([f])}`);
console.log(`the package    ${size(all)}`);
console.log(`signals and machines: ${size(["clock.ts", "machine.ts", "runtime.ts"])}, focus, tokens and requests included; the target is 6 kB`);
