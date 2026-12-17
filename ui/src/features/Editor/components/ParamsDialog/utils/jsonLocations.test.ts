import { describe, expect, it } from "vitest";

import {
  locateField,
  pathKeyAtOffset,
  scanJsonLocations,
} from "./jsonLocations";

const text = JSON.stringify(
  { name: "a", opts: { "a.b": 1, list: [10, { x: true }] }, empty: {} },
  null,
  2,
);
const locations = scanJsonLocations(text);
if (!locations) throw new Error("Locations not found");
const at = (needle: string, shift = 0) =>
  pathKeyAtOffset(locations, text.indexOf(needle) + shift);

describe("scanJsonLocations", () => {
  it("spans a property from its key to the end of its value", () => {
    const name = locations.get("name");
    if (!name) throw new Error("Name location not found");
    expect(text.slice(name.start, name.end)).toBe('"name": "a"');
    const x = locations.get("opts.list.1.x");
    if (!x) throw new Error("X location not found");
    expect(text.slice(x.start, x.end)).toBe('"x": true');
  });

  it("keys a dotted map key the way the form does", () => {
    expect(locations.has("opts.a~1b")).toBe(true);
  });

  it("returns undefined for text that does not parse", () => {
    for (const bad of ['{"a": }', '{"a": 1', "{a: 1}", '{"a": 1} x', ""]) {
      expect(scanJsonLocations(bad)).toBeUndefined();
    }
  });

  it("handles escapes inside strings", () => {
    const escaped = scanJsonLocations('{"q\\"k": "v\\\\"}');
    if (!escaped) throw new Error("Escaped location not found");
    expect(escaped.has('q"k')).toBe(true);
  });
});

describe("pathKeyAtOffset", () => {
  it("finds the deepest field under the cursor", () => {
    expect(at('"name"', 2)).toBe("name");
    expect(at("true")).toBe("opts.list.1.x");
    expect(at("10")).toBe("opts.list.0");
    expect(at('"list"', 1)).toBe("opts.list");
  });

  it("is null at the root", () => {
    expect(pathKeyAtOffset(locations, 0)).toBeNull();
  });
});

describe("locateField", () => {
  it("falls back to the nearest ancestor shown in the text", () => {
    expect(locateField(locations, ["opts", "missing"])).toBe(
      locations.get("opts"),
    );
    expect(locateField(locations, ["absent"])).toBeUndefined();
  });
});
