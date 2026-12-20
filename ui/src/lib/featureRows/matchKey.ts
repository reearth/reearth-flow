/**
 * A feature id or attribute value as a string to match features by, so the
 * worker and the page compare the same thing. Null when there is nothing to
 * match on.
 */
export function matchKeyOf(value: unknown): string | null {
  if (value === null || value === undefined || value === "") return null;
  return typeof value === "string" ? value : JSON.stringify(value);
}
