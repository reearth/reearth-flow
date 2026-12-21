import { isEqual } from "lodash-es";

import {
  deleteAtPath,
  getAtPath,
  parsePathKey,
  pathKey,
  setAtPath,
} from "@flow/lib/schemaForm";
import type { FieldPath } from "@flow/lib/schemaForm";

export type JsonEditPatch = {
  /** Dot path, encoded by `pathKey`; `""` is the root. */
  path: string;
  /** `undefined` deletes the key. */
  value: unknown;
};

const isPlainObject = (value: unknown): value is Record<string, unknown> =>
  value !== null && typeof value === "object" && !Array.isArray(value);

/**
 * The base row at `index` now sits in another slot of `local`, one whose own row
 * also changed; equal rows that stayed put do not count as a move.
 */
const rowMoved = (base: unknown, local: unknown, index: string | number) => {
  if (!Array.isArray(base) || !Array.isArray(local)) return false;
  if (typeof index !== "number" || isEqual(base[index], local[index])) {
    return false;
  }
  return local.some(
    (row, other) =>
      other !== index &&
      isEqual(row, base[index]) &&
      !isEqual(row, base[other]),
  );
};

const sameShape = (base: unknown, local: unknown) =>
  isPlainObject(base)
    ? isPlainObject(local)
    : Array.isArray(base)
      ? Array.isArray(local) && local.length === base.length
      : true;

/**
 * Draft patches that turn `base` into `next`: one per changed leaf inside
 * objects, and inside arrays that kept their length where `canSplitArray` allows.
 * Any other change replaces the value at its path whole.
 */
export const diffParams = (
  base: unknown,
  next: unknown,
  /** Whether an equal-length array at this path may be patched per element. */
  canSplitArray: (path: FieldPath) => boolean = () => true,
): JsonEditPatch[] => {
  const patches: JsonEditPatch[] = [];

  const walk = (a: unknown, b: unknown, path: FieldPath) => {
    if (isEqual(a, b)) return;

    if (
      Array.isArray(a) &&
      Array.isArray(b) &&
      a.length === b.length &&
      canSplitArray(path)
    ) {
      // An index loop, not `forEach`, so a hole in either array is compared too.
      // Element paths match the form's; a concurrent resize elsewhere can still
      // merge them into the wrong slot, as it can for the form.
      for (let index = 0; index < a.length; index++) {
        walk(a[index], b[index], [...path, index]);
      }
      return;
    }

    if (!isPlainObject(a) || !isPlainObject(b)) {
      patches.push({ path: pathKey(path), value: b });
      return;
    }

    const keys = new Set([...Object.keys(a), ...Object.keys(b)]);
    for (const key of keys) {
      walk(getAtPath(a, [key]), getAtPath(b, [key]), [...path, key]);
    }
  };

  walk(base, next, []);
  return patches;
};

/**
 * Folds remote patches into `base`, the value the store is believed to hold, and
 * into `local`, the text's value, only where the text still matches `base`. An
 * edit not yet sent is therefore kept, and wins when it is sent.
 */
export const rebaseRemote = (
  base: unknown,
  local: unknown,
  remote: JsonEditPatch[],
): { base: unknown; local: unknown } => {
  const apply = (target: unknown, segments: FieldPath, value: unknown) =>
    value === undefined
      ? (deleteAtPath(target, segments) ?? {})
      : setAtPath(target, segments, value);

  let nextBase = base;
  let nextLocal = local;
  for (const { path, value } of remote) {
    const segments = parsePathKey(path);
    // Nothing is patched under a container the user removed, retyped or resized
    // locally, or under an array row they moved to another index.
    const ancestorKept = segments.every((_, index) => {
      const prefix = segments.slice(0, index);
      // Moves are judged against the values given, which earlier patches in
      // this batch have not yet changed.
      return (
        sameShape(getAtPath(nextBase, prefix), getAtPath(nextLocal, prefix)) &&
        !rowMoved(
          getAtPath(base, prefix),
          getAtPath(local, prefix),
          segments[index],
        )
      );
    });
    const untouched =
      ancestorKept &&
      isEqual(getAtPath(nextLocal, segments), getAtPath(nextBase, segments));
    nextBase = apply(nextBase, segments, value);
    if (untouched) nextLocal = apply(nextLocal, segments, value);
  }
  return { base: nextBase, local: nextLocal };
};

/**
 * The single replacement that turns `before` into `after`: everything between
 * their common prefix and common suffix. Offsets are into `before`.
 */
export const textReplacement = (
  before: string,
  after: string,
): { start: number; end: number; text: string } => {
  const max = Math.min(before.length, after.length);
  let prefix = 0;
  while (prefix < max && before[prefix] === after[prefix]) prefix++;
  let suffix = 0;
  while (
    suffix < max - prefix &&
    before[before.length - 1 - suffix] === after[after.length - 1 - suffix]
  ) {
    suffix++;
  }
  return {
    start: prefix,
    end: before.length - suffix,
    text: after.slice(prefix, after.length - suffix),
  };
};
