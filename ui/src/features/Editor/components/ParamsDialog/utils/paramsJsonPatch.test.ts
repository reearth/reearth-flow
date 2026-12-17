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
