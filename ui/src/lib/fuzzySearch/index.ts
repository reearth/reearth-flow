import Fuse from "fuse.js";
import { useMemo } from "react";

// Scores run from 0 (exact) to 1 (unrelated); matches scoring above this are dropped.
export const FUZZY_SEARCH_THRESHOLD = 0.3;

// Scores within the same band count as a tie, broken by the shorter text.
const SCORE_BAND = 0.02;

// Keys name string fields; the first key also breaks ties between equal scores.
export type FuzzySearchKeys<T> = readonly [
  keyof T & string,
  ...(keyof T & string)[],
];

export const createFuzzySearch = <T>(items: T[], keys: FuzzySearchKeys<T>) =>
  new Fuse(items, {
    keys: [...keys],
    threshold: FUZZY_SEARCH_THRESHOLD,
    includeScore: true,
    // Score a match the same wherever it falls in the text, whatever the text's word count.
    ignoreLocation: true,
    ignoreFieldNorm: true,
    // Space-separated words must each match, so "attr man" finds "Attribute Manager".
    useExtendedSearch: true,
  });

// Returns the items matching the query, best match first, or all items for an empty query.
export const fuzzySearch = <T>(
  fuse: Fuse<T>,
  items: T[],
  query: string,
  keys: FuzzySearchKeys<T>,
): T[] => {
  const q = query.trim();
  if (!q) return items;

  const band = (score = 0) => Math.floor(score / SCORE_BAND);
  const textLength = (item: T) => String(item[keys[0]] ?? "").length;
  return fuse
    .search(q)
    .sort(
      (a, b) =>
        band(a.score) - band(b.score) ||
        textLength(a.item) - textLength(b.item),
    )
    .map((result) => result.item);
};

// `keys` must be a stable reference, or the index is rebuilt on every render.
export const useFuzzySearch = <T>(
  items: T[],
  query: string,
  keys: FuzzySearchKeys<T>,
): T[] => {
  const fuse = useMemo(() => createFuzzySearch(items, keys), [items, keys]);
  return useMemo(
    () => fuzzySearch(fuse, items, query, keys),
    [fuse, items, query, keys],
  );
};
