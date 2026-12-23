// npm run soak [-- SECONDS | --hours N] [--seed N]: the soak harness, for a minute if nothing is said. A seed that found
// something finds it again.

import { TOLERANCE, soak } from "./harness.js";

const args = process.argv.slice(2);
const option = (name: string): number | null => (args.includes(name) ? Number(args[args.indexOf(name) + 1]) : null);
const hours = option("--hours");
const seconds = hours !== null ? hours * 3600 : Number(args[0]?.startsWith("--") ? 60 : (args[0] ?? 60));
if (!(seconds > 0)) {
  console.error("usage: npm run soak [-- SECONDS | --hours N] [--seed N]");
  process.exit(2);
}
const seed = option("--seed") ?? Date.now() % 0xffffffff;
const r = await soak(seconds, seed);
console.log(`seed ${seed}: ${r.events} events, ${r.hours.toFixed(1)} hours of virtual time, ${r.opened} components opened`);
console.log(`${r.timers} timers on the clock of the host: the latest ${r.late.toFixed(1)} ms late, and of those that the host set with them, ${r.hostLate.toFixed(1)}; tolerance ${TOLERANCE}`);
console.log(`heap after a quarter ${r.heap[0].toFixed(1)} MB, at the end ${r.heap[1].toFixed(1)} MB`);
for (const f of r.failures) console.log(`FAILED: ${f}`);
console.log(r.failures.length ? "the soak found an error" : "nothing found: UI-501, UI-503, leaks, stale signals, timers out of tolerance");
process.exit(r.failures.length ? 1 : 0);
