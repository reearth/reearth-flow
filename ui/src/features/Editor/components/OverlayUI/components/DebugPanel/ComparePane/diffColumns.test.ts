import { describe, expect, it } from "vitest";

import { diffColumns } from "./diffColumns";

describe("diffColumns", () => {
  it("lists the columns only the compared port has, and only the main has", () => {
    expect(diffColumns(["a", "b", "c"], ["b", "c", "d", "e"])).toEqual({
      added: ["d", "e"],
      removed: ["a"],
    });
  });

  it("finds nothing when both ports have the same columns in any order", () => {
    expect(diffColumns(["a", "b"], ["b", "a"])).toEqual({
      added: [],
      removed: [],
    });
  });
});
