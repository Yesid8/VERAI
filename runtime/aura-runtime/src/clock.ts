// Time (2.7, "Time"): the host's monotonic clock in production, a virtual one in tests.

export interface Clock {
  /** Milliseconds, never going backwards. */
  now(): number;
  /** Calls `wake` once, not before `at`. Returns a function that takes the call back. */
  at(at: number, wake: () => void): () => void;
}

/** The longest wait that `setTimeout` takes. */
const LONGEST = 0x7fffffff;

/** The clock of the host. */
export function hostClock(): Clock {
  return {
    now: () => performance.now(),
    at(at, wake) {
      const wait = Math.min(LONGEST, Math.max(0, Math.ceil(at - performance.now())));
      const id = setTimeout(wake, wait);
      return () => clearTimeout(id);
    },
  };
}

/** A clock that moves only when it is told to. */
export class VirtualClock implements Clock {
  private time = 0;
  private count = 0;
  private readonly waiting = new Map<number, { at: number; wake: () => void }>();

  now(): number {
    return this.time;
  }

  at(at: number, wake: () => void): () => void {
    const id = this.count++;
    this.waiting.set(id, { at, wake });
    return () => void this.waiting.delete(id);
  }

  /** Moves the time forward, stopping at every moment for which something waits. */
  advance(ms: number): void {
    const end = this.time + ms;
    for (;;) {
      let next: number | undefined;
      for (const [id, w] of this.waiting) {
        const first = next === undefined ? undefined : this.waiting.get(next);
        if (w.at <= end && (first === undefined || w.at < first.at)) next = id;
      }
      const due = next === undefined ? undefined : this.waiting.get(next);
      if (next === undefined || due === undefined) break;
      this.waiting.delete(next);
      this.time = Math.max(this.time, due.at);
      due.wake();
    }
    this.time = end;
  }
}
