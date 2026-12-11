import { describe, expect, test } from "vitest";

import { createFuzzySearch, fuzzySearch } from ".";
import type { FuzzySearchKeys } from ".";

type Item = { name: string; description: string };

const KEYS: FuzzySearchKeys<Item> = ["name"];

const items: Item[] = [
  "PLATEAU4.AttributeFlattener",
  "PLATEAU4.GmlNameCodeSpaceValidator",
  "Attribute Aggregator",
  "Attribute Manager",
  "Attribute Mapper",
  "CSV Reader",
  "CSV Writer",
  "CityGML Reader",
  "Feature Filter",
  "Geometry Filter",
  "Geometry Value Filter",
].map((name) => ({ name, description: "Reads an object from a file" }));

const search = (query: string) =>
  fuzzySearch(createFuzzySearch(items, KEYS), items, query, KEYS).map(
    (item) => item.name,
  );

describe("fuzzySearch", () => {
  test("returns every item, in order, for an empty or blank query", () => {
    expect(search("")).toEqual(items.map((item) => item.name));
    expect(search("   ")).toEqual(items.map((item) => item.name));
  });

  test("tolerates typos", () => {
    expect(search("atribute")).toContain("Attribute Manager");
    expect(search("geomtry filter")[0]).toBe("Geometry Filter");
  });

  test("requires every space-separated word to match", () => {
    expect(search("attr man")).toEqual(["Attribute Manager"]);
  });

  test("breaks equal scores in favour of the shorter name", () => {
    expect(search("atribute").slice(0, 3)).toEqual([
      "Attribute Mapper",
      "Attribute Manager",
      "Attribute Aggregator",
    ]);
  });

  test("ranks an exact match above a fuzzy one", () => {
    expect(search("geometry filter")).toEqual([
      "Geometry Filter",
      "Geometry Value Filter",
    ]);
  });

  test("drops weak matches", () => {
    expect(search("csv")).toEqual(["CSV Reader", "CSV Writer"]);
  });

  test("searches only the given keys", () => {
    expect(search("object")).toEqual([]);
  });
});
