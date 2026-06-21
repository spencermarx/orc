// Shallow equality for `useProjection` slices. A `domain/` selector that flattens or
// filters allocates a FRESH array/object each call, so a naive `Object.is` would
// re-render every consumer on every unrelated delta. These compare element/field
// references (stable within a snapshot) so an unchanged slice keeps its previous
// reference — the selector-stability discipline the bento needs (design risk #2).

/** Shallow per-element reference equality for two readonly arrays. */
export function shallowArrayEqual<T>(a: readonly T[], b: readonly T[]): boolean {
  if (a === b) return true;
  if (a.length !== b.length) return false;
  for (let i = 0; i < a.length; i++) if (!Object.is(a[i], b[i])) return false;
  return true;
}
