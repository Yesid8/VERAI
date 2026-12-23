// npm run soak [-- SECONDS | --hours N]: the soak harness, for a minute if nothing is said.

import { TOLERANCE, soak } from "./harness.js";

const args = process.argv.slice(2);
const hours = args.indexOf("--hours");
const seconds = hours >= 0 ? Number(args[hours + 1]) * 3600 : Number(args[0] ?? 60);
if (!(seconds > 0)) {
  console.error("usage: npm run soak [-- SECONDS | --hours N]");
  process.exit(2);
}
const seed = Date.now() % 0xffffffff;
const r = await soak(seconds, seed);
console.log(`seed ${seed}: ${r.events} events, ${r.hours.toFixed(1)} hours of virtual time, ${r.opened} components opened`);
console.log(`${r.timers} timers on the clock of the host: the latest ${r.late.toFixed(1)} ms late, tolerance ${TOLERANCE}; the host itself, ${r.hostLate.toFixed(1)}`);
console.log(`heap after a quarter ${r.heap[0].toFixed(1)} MB, at the end ${r.heap[1].toFixed(1)} MB`);
for (const f of r.failures) console.log(`FAILED: ${f}`);
console.log(r.failures.length ? "the soak found an error" : "nothing found: UI-501, UI-503, leaks, stale signals, timers out of tolerance");
process.exit(r.failures.length ? 1 : 0);
