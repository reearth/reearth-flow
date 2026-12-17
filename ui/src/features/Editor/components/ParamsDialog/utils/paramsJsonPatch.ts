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

const sameShape = (base: unknown, local: unknown) =>
  isPlainObject(base)
    ? isPlainObject(local)
    : Array.isArray(base)
      ? Array.isArray(local) && local.length === base.length
      : true;

/**
 * The smallest set of draft patches that turns `base` into `next`.
 *
 * Objects, empty ones included, are descended into, and so are arrays that kept
 * their length; anything else is replaced whole, since a resized array's indices
 * shift. Patching per path keeps a JSON edit from overwriting what a
 * collaborator changed meanwhile.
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
    // A container the user removed, retyped or resized locally is not patched
    // under them: a resized array's indices no longer line up.
    const ancestorKept = segments.every((_, index) => {
      const prefix = segments.slice(0, index);
      return sameShape(
        getAtPath(nextBase, prefix),
        getAtPath(nextLocal, prefix),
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
