import { describe, expect, test } from "vitest";

import { sortedJsonStringify } from "./sortedJsonStringify";

describe("sortedJsonStringify", () => {
  test("gives the same string whatever order the keys came in", () => {
    expect(sortedJsonStringify({ b: 1, a: { d: 2, c: [3] } })).toBe(
      sortedJsonStringify({ a: { c: [3], d: 2 }, b: 1 }),
    );
  });

  test("keeps an own __proto__ key", () => {
    const a = JSON.parse('{"__proto__":{"value":1}}');
    const b = JSON.parse('{"__proto__":{"value":2}}');

    expect(sortedJsonStringify(a)).toBe('{"__proto__":{"value":1}}');
    expect(sortedJsonStringify(a)).not.toBe(sortedJsonStringify(b));
  });
});
