/** How well `label` answers `q`: every word of `q` in it (a word's start scores more), else null. */
export function score(label: string, q: string): number | null {
  const l = label.toLowerCase(), words = q.toLowerCase().split(/\s+/).filter(Boolean);
  let s = 0;
  for (const w of words) {
    const at = l.indexOf(w);
    if (at < 0) return null;
    s += at === 0 ? 3 : /[\s(:,.\-/]/.test(l[at - 1]) ? 2 : 1;
  }
  return s;
}
