/** The log's lines as runs: [first line, how many]; three or more warnings of one code in a row one run,
 *  every other line a run of its own. */
export function logRuns(log: string[]): [number, number][] {
  const code = (l: string) => /^warning\[([A-Z]+\d+)\]/.exec(l)?.[1];
  const out: [number, number][] = [];
  for (let i = 0; i < log.length; ) {
    const c = code(log[i]);
    let n = 1;
    while (c && i + n < log.length && code(log[i + n]) === c) n++;
    if (n >= 3) out.push([i, n]);
    else for (let k = 0; k < n; k++) out.push([i + k, 1]);
    i += n;
  }
  return out;
}
