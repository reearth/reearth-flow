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
 * The smallest set of draft patches that turns `base` into `next`.
 *
 * Objects, empty ones included, are descended into; arrays, primitives and
 * `null` are replaced whole. Patching per path keeps a JSON edit from overwriting fields a
 * collaborator changed meanwhile.
 */
export const diffParams = (base: unknown, next: unknown): JsonEditPatch[] => {
  const patches: JsonEditPatch[] = [];

  const walk = (a: unknown, b: unknown, path: FieldPath) => {
    if (isEqual(a, b)) return;

    if (!isPlainObject(a) || !isPlainObject(b)) {
      patches.push({ path: pathKey(path), value: b });
      return;
    }

    const keys = new Set([...Object.keys(a), ...Object.keys(b)]);
    for (const key of keys) {
      walk(a[key], b[key], [...path, key]);
    }
  };

  walk(base, next, []);
  return patches;
};

/**
 * Folds changes made elsewhere into the editor's state.
 *
 * `base` is the value the store is believed to hold and `local` the value the
 * text holds. Every remote patch moves `base`; it moves `local` only where the
 * text still matches `base`, so an edit not yet sent is kept and wins when it is.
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
    // An object the user removed or retyped locally is not rebuilt under them.
    const ancestorKept = segments
      .slice(0, -1)
      .every(
        (_, index) =>
          !isPlainObject(getAtPath(nextBase, segments.slice(0, index + 1))) ||
          isPlainObject(getAtPath(nextLocal, segments.slice(0, index + 1))),
      );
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
