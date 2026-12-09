// Stringifies with object keys sorted, so equal objects always give the same
// string whatever order their keys came in, as from a Yjs map or the server.
export function sortedJsonStringify(obj: unknown): string {
  return JSON.stringify(obj, (_, value) => {
    if (value !== null && typeof value === "object" && !Array.isArray(value)) {
      return Object.keys(value as object)
        .sort()
        .reduce(
          (sorted: Record<string, unknown>, key) => {
            sorted[key] = (value as Record<string, unknown>)[key];
            return sorted;
          },
          // Without a prototype, an own "__proto__" key is kept as a key.
          Object.create(null) as Record<string, unknown>,
        );
    }
    return value;
  });
}
