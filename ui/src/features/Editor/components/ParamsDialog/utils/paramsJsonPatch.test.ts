import { describe, expect, it } from "vitest";

import { applyMergedPatch } from "./paramsAwareness";
import type { NodeDrafts } from "./paramsAwareness";
import { diffParams, rebaseRemote, textReplacement } from "./paramsJsonPatch";

const asDrafts = (
  patches: ReturnType<typeof diffParams>,
  clientId = "me",
  seq = 1,
): NodeDrafts => ({
  [clientId]: {
    paramsPatch: Object.fromEntries(
      patches.map(({ path, value }) => [path, { value, updatedAt: 0, seq }]),
    ),
  },
});

const roundTrip = (base: unknown, next: unknown) =>
  applyMergedPatch(base, asDrafts(diffParams(base, next)), "paramsPatch");

describe("diffParams", () => {
  it("returns nothing when the values are equal", () => {
    expect(
      diffParams({ a: 1, b: { c: [1] } }, { b: { c: [1] }, a: 1 }),
    ).toEqual([]);
  });

  it("patches only the leaves that changed", () => {
    expect(
      diffParams(
        { a: 1, nested: { b: 2, c: 3 } },
        { a: 1, nested: { b: 9, c: 3 } },
      ),
    ).toEqual([{ path: "nested.b", value: 9 }]);
  });

  it("replaces an array whole", () => {
    expect(diffParams({ list: [1, 2, 3] }, { list: [1, 3] })).toEqual([
      { path: "list", value: [1, 3] },
    ]);
  });

  it("deletes a removed key", () => {
    const patches = diffParams({ a: 1, b: 2 }, { a: 1 });
    expect(patches).toEqual([{ path: "b", value: undefined }]);
    expect(roundTrip({ a: 1, b: 2 }, { a: 1 })).toEqual({ a: 1 });
  });

  it("keeps null distinct from absence", () => {
    expect(roundTrip({ a: 1 }, { a: null })).toEqual({ a: null });
    expect(roundTrip({ a: null }, {})).toEqual({});
  });

  it("writes an empty object rather than dropping it", () => {
    expect(roundTrip({}, { opts: {} })).toEqual({ opts: {} });
    expect(roundTrip({ opts: { x: 1 } }, { opts: {} })).toEqual({ opts: {} });
  });

  it("patches the root when it is not an object", () => {
    expect(diffParams({ a: 1 }, "raw")).toEqual([{ path: "", value: "raw" }]);
    expect(roundTrip({ a: 1 }, ["x"])).toEqual(["x"]);
  });

  it("round-trips map keys containing dots and digits", () => {
    const base = { inline: { "bldg:Building": { "a.b": 1 }, "0": "zero" } };
    const next = { inline: { "bldg:Building": { "a.b": 2 }, "0": "nil" } };
    expect(roundTrip(base, next)).toEqual(next);
  });

  it("leaves a collaborator's concurrent change to another field alone", () => {
    const base = { a: 1, b: 1 };
    const theirs: NodeDrafts = {
      them: { paramsPatch: { b: { value: 2, updatedAt: 0, seq: 1 } } },
    };
    // This client edited `a` from a text that still showed the old `b`.
    const mine = asDrafts(diffParams(base, { a: 5, b: 1 }), "me", 2);
    expect(
      applyMergedPatch(base, { ...theirs, ...mine }, "paramsPatch"),
    ).toEqual({ a: 5, b: 2 });
  });
});

describe("diffParams on empty objects", () => {
  it("adds a key to an empty object as its own patch", () => {
    expect(diffParams({}, { a: 1 })).toEqual([{ path: "a", value: 1 }]);
    expect(diffParams({ o: { x: 1 } }, { o: {} })).toEqual([
      { path: "o.x", value: undefined },
    ]);
  });

  it("merges two clients' additions to the same empty object", () => {
    const base = { opts: {} };
    const theirs = asDrafts(diffParams(base, { opts: { y: 2 } }), "them", 1);
    const mine = asDrafts(diffParams(base, { opts: { x: 1 } }), "me", 2);
    expect(
      applyMergedPatch(base, { ...theirs, ...mine }, "paramsPatch"),
    ).toEqual({ opts: { x: 1, y: 2 } });
  });
});

describe("rebaseRemote", () => {
  it("applies a remote change where the text matches the store", () => {
    expect(
      rebaseRemote({ a: 1, b: 1 }, { a: 1, b: 1 }, [{ path: "b", value: 2 }]),
    ).toEqual({ base: { a: 1, b: 2 }, local: { a: 1, b: 2 } });
  });

  it("keeps an unsent local edit at the same path", () => {
    expect(rebaseRemote({ a: 1 }, { a: 5 }, [{ path: "a", value: 2 }])).toEqual(
      { base: { a: 2 }, local: { a: 5 } },
    );
  });

  it("keeps an unsent edit inside a subtree the remote replaced", () => {
    expect(
      rebaseRemote({ o: { x: 1 } }, { o: { x: 9 } }, [
        { path: "o", value: [] },
      ]),
    ).toEqual({ base: { o: [] }, local: { o: { x: 9 } } });
  });

  it("does not rebuild an object the user deleted locally", () => {
    expect(
      rebaseRemote({ o: { x: 1 }, a: 1 }, { a: 1 }, [
        { path: "o.y", value: 2 },
        { path: "a", value: 3 },
      ]),
    ).toEqual({ base: { o: { x: 1, y: 2 }, a: 3 }, local: { a: 3 } });
  });

  it("still merges into an object both sides kept", () => {
    expect(
      rebaseRemote({ o: { x: 1 } }, { o: { x: 5 } }, [
        { path: "o.y", value: 2 },
      ]),
    ).toEqual({ base: { o: { x: 1, y: 2 } }, local: { o: { x: 5, y: 2 } } });
  });

  it("deletes a key the remote deleted", () => {
    expect(
      rebaseRemote({ a: 1, b: 1 }, { a: 1, b: 1 }, [
        { path: "b", value: undefined },
      ]),
    ).toEqual({ base: { a: 1 }, local: { a: 1 } });
  });

  it("changes nothing for the echo of the client's own sent edit", () => {
    const sent = { a: 5 };
    expect(rebaseRemote(sent, sent, [{ path: "a", value: 5 }])).toEqual({
      base: sent,
      local: sent,
    });
  });
});

describe("textReplacement", () => {
  const apply = (before: string, after: string) => {
    const { start, end, text } = textReplacement(before, after);
    return before.slice(0, start) + text + before.slice(end);
  };

  it("replaces only the changed span", () => {
    expect(textReplacement('{"a": 1, "b": 2}', '{"a": 1, "b": 30}')).toEqual({
      start: 14,
      end: 15,
      text: "30",
    });
  });

  it("reproduces the new text for insertions, deletions and repeats", () => {
    for (const [before, after] of [
      ["abc", "abXc"],
      ["abXc", "abc"],
      ["aaaa", "aa"],
      ["", "x"],
      ["x", ""],
      ["same", "same"],
    ]) {
      expect(apply(before, after)).toBe(after);
    }
  });
});

describe("arrays", () => {
  it("patches an array that kept its length per element, and replaces a resized one", () => {
    expect(diffParams({ list: ["a", "b"] }, { list: ["a", "B"] })).toEqual([
      { path: "list.1", value: "B" },
    ]);
    expect(diffParams({ rules: [{ n: 1 }] }, { rules: [{ n: 2 }] })).toEqual([
      { path: "rules.0.n", value: 2 },
    ]);
    expect(diffParams({ list: ["a"] }, { list: ["a", "b"] })).toEqual([
      { path: "list", value: ["a", "b"] },
    ]);
  });

  it("keeps a collaborator's edit to another element across an unsent local edit", () => {
    const stored = { list: ["A", "B"] };
    // The collaborator sets B2 through the form while this client has A2 unsent.
    const theirs: NodeDrafts = {
      them: {
        paramsPatch: { "list.1": { value: "B2", updatedAt: 0, seq: 1 } },
      },
    };
    const remote = diffParams(
      stored,
      applyMergedPatch(stored, theirs, "paramsPatch"),
    );
    const { base, local } = rebaseRemote(stored, { list: ["A2", "B"] }, remote);
    expect(local).toEqual({ list: ["A2", "B2"] });

    const mine = asDrafts(diffParams(base, local), "me", 2);
    expect(
      applyMergedPatch(stored, { ...theirs, ...mine }, "paramsPatch"),
    ).toEqual({ list: ["A2", "B2"] });
  });

  it("replaces an array whole when told it may not be split", () => {
    expect(
      diffParams({ list: ["a", "b"] }, { list: ["a", "B"] }, () => false),
    ).toEqual([{ path: "list", value: ["a", "B"] }]);
  });

  it("compares a hole in an array like any other element", () => {
    // eslint-disable-next-line no-sparse-arrays
    const sparse = [, "B"];
    expect(diffParams({ list: sparse }, { list: ["A", "B"] })).toEqual([
      { path: "list.0", value: "A" },
    ]);
  });

  it("does not patch under a root the user changed to a non-object", () => {
    expect(rebaseRemote({}, 5, [{ path: "x", value: 1 }])).toEqual({
      base: { x: 1 },
      local: 5,
    });
  });

  it("does not patch into an array the user resized locally", () => {
    expect(
      rebaseRemote({ list: ["A", "B"] }, { list: ["A", "X", "B"] }, [
        { path: "list.1", value: "B2" },
      ]),
    ).toEqual({
      base: { list: ["A", "B2"] },
      local: { list: ["A", "X", "B"] },
    });
  });
});

describe("__proto__ keys", () => {
  it("round-trips an own __proto__ key as data, object or primitive", () => {
    for (const json of ['{"__proto__": {"x": 1}}', '{"__proto__": 5}']) {
      const next = JSON.parse(json);
      const patches = diffParams({}, next);
      expect(patches).toEqual([{ path: "__proto__", value: next.__proto__ }]);
      const merged = roundTrip({}, next) as object;
      expect(Object.prototype.hasOwnProperty.call(merged, "__proto__")).toBe(
        true,
      );
      expect(Object.getPrototypeOf(merged)).toBe(Object.prototype);
      expect(merged).toEqual(next);
    }
  });

  it("merges a leaf inside an own __proto__ object independently", () => {
    const base = JSON.parse('{"__proto__": {"x": 1}, "a": 1}');
    const next = JSON.parse('{"__proto__": {"x": 2}, "a": 1}');
    expect(diffParams(base, next)).toEqual([{ path: "__proto__.x", value: 2 }]);
  });
});

describe("merging after a local reorder", () => {
  it("does not apply an edit to a row the user moved", () => {
    const a = { name: "a", value: "x" };
    const b = { name: "b", value: "x" };
    expect(
      rebaseRemote({ ops: [a, b] }, { ops: [b, a] }, [
        { path: "ops.1.value", value: "y" },
      ]),
    ).toEqual({
      base: { ops: [a, { ...b, value: "y" }] },
      local: { ops: [b, a] },
    });
  });

  it("skips every patch of a batch to a moved row, not only the first", () => {
    const a = { name: "a", value: "x" };
    const b = { name: "b", value: "x" };
    expect(
      rebaseRemote({ ops: [a, b] }, { ops: [b, a] }, [
        { path: "ops.1.name", value: "z" },
        { path: "ops.1.value", value: "y" },
      ]).local,
    ).toEqual({ ops: [b, a] });
  });

  it("does not take an edit to one of two equal rows for a move", () => {
    const r = { name: "r", value: "x" };
    expect(
      rebaseRemote({ ops: [r, r] }, { ops: [{ ...r, name: "R" }, r] }, [
        { path: "ops.0.value", value: "y" },
      ]).local,
    ).toEqual({ ops: [{ name: "R", value: "y" }, r] });
  });

  it("still applies an edit to a row the user edited in place", () => {
    expect(
      rebaseRemote(
        { ops: [{ name: "a", value: "x" }] },
        { ops: [{ name: "A", value: "x" }] },
        [{ path: "ops.0.value", value: "y" }],
      ).local,
    ).toEqual({ ops: [{ name: "A", value: "y" }] });
  });

  it("merges a stale child key under an array without throwing", () => {
    const drafts: NodeDrafts = {
      a: { paramsPatch: { x: { value: ["v"], updatedAt: 0, seq: 1 } } },
      b: { paramsPatch: { "x.length": { value: 0, updatedAt: 0, seq: 2 } } },
    };
    expect(applyMergedPatch({ x: {} }, drafts, "paramsPatch")).toEqual({
      x: ["v"],
    });
  });
});
