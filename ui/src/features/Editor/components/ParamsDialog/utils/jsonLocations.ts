import { pathKey } from "@flow/lib/schemaForm";
import type { FieldPath } from "@flow/lib/schemaForm";

/** Where one value sits in the text; a property's span starts at its key. */
export type JsonLocation = {
  path: FieldPath;
  start: number;
  end: number;
};

/**
 * Every value's span in a strict JSON text, keyed by `pathKey`, or `undefined`
 * when the text does not parse.
 */
export const scanJsonLocations = (
  text: string,
): Map<string, JsonLocation> | undefined => {
  const locations = new Map<string, JsonLocation>();
  let i = 0;

  const fail = (): never => {
    throw new SyntaxError("Invalid JSON");
  };
  const skipWhitespace = () => {
    while (i < text.length && " \t\n\r".includes(text[i])) i++;
  };
  const expect = (char: string) => {
    if (text[i] !== char) fail();
    i++;
  };

  const readString = (): string => {
    const start = i;
    expect('"');
    while (i < text.length && text[i] !== '"') {
      i += text[i] === "\\" ? 2 : 1;
    }
    expect('"');
    return JSON.parse(text.slice(start, i));
  };

  const readValue = (path: FieldPath, spanStart?: number) => {
    skipWhitespace();
    const start = i;
    const char = text[i];

    if (char === "{") {
      i++;
      skipWhitespace();
      if (text[i] === "}") {
        i++;
      } else {
        for (;;) {
          skipWhitespace();
          const keyStart = i;
          const key = readString();
          skipWhitespace();
          expect(":");
          readValue([...path, key], keyStart);
          skipWhitespace();
          if (text[i] === ",") {
            i++;
            continue;
          }
          expect("}");
          break;
        }
      }
    } else if (char === "[") {
      i++;
      skipWhitespace();
      if (text[i] === "]") {
        i++;
      } else {
        for (let index = 0; ; index++) {
          readValue([...path, index]);
          skipWhitespace();
          if (text[i] === ",") {
            i++;
            continue;
          }
          expect("]");
          break;
        }
      }
    } else if (char === '"') {
      readString();
    } else {
      while (i < text.length && !",}] \t\n\r".includes(text[i])) i++;
      if (i === start) fail();
      JSON.parse(text.slice(start, i));
    }

    locations.set(pathKey(path), { path, start: spanStart ?? start, end: i });
  };

  try {
    readValue([]);
    skipWhitespace();
    if (i !== text.length) fail();
  } catch {
    return undefined;
  }
  return locations;
};

/**
 * The key of the deepest value whose span holds `offset`, or `null` at the
 * root. Whitespace between properties belongs to the enclosing value.
 */
export const pathKeyAtOffset = (
  locations: Map<string, JsonLocation>,
  offset: number,
): string | null => {
  let best: JsonLocation | undefined;
  for (const location of locations.values()) {
    if (offset < location.start || offset > location.end) continue;
    if (!best || location.path.length > best.path.length) best = location;
  }
  return best && best.path.length > 0 ? pathKey(best.path) : null;
};

/**
 * The span to mark for a field someone has focused: the field itself, or its
 * nearest ancestor shown in the text when the field is absent. Never the root.
 */
export const locateField = (
  locations: Map<string, JsonLocation>,
  path: FieldPath,
): JsonLocation | undefined => {
  for (let length = path.length; length > 0; length--) {
    const location = locations.get(pathKey(path.slice(0, length)));
    if (location) return location;
  }
  return undefined;
};
