import { Editor, useMonaco } from "@monaco-editor/react";
import type { Monaco, OnMount } from "@monaco-editor/react";
import type { JSONSchema7 } from "json-schema";
import { isEqual } from "lodash-es";
import {
  useCallback,
  useEffect,
  useImperativeHandle,
  useMemo,
  useRef,
  useState,
} from "react";

import { useT } from "@flow/lib/i18n";
import {
  applyDefaults,
  compile,
  getAtPath,
  isValid,
  parsePathKey,
  validate,
} from "@flow/lib/schemaForm";
import { defineMonacoThemes, monacoThemeName, useTheme } from "@flow/lib/theme";
import type { AwarenessUser } from "@flow/types";

import {
  diffParams,
  rebaseRemote,
  textReplacement,
} from "../../utils/paramsJsonPatch";
import type { JsonEditPatch } from "../../utils/paramsJsonPatch";

import { useJsonPresence } from "./useJsonPresence";

type MonacoEditor = Parameters<OnMount>[0];

/** Text that did not parse when the editor closed, with what it was edited against. */
export type JsonBuffer = { text: string; base: unknown; seen: unknown };

export type ParamsJsonEditorHandle = {
  /** Sends any edit still waiting for the typing pause. */
  flush: () => void;
  /** The text and its sync state if it does not parse, to hand back via `restore`. */
  unparsedBuffer: () => JsonBuffer | undefined;
};

type Props = {
  ref?: React.Ref<ParamsJsonEditorHandle>;
  readonly?: boolean;
  nodeId: string;
  /** The action's schema, exactly as the engine published it. */
  schema?: JSONSchema7;
  actionName?: string;
  /** The params with every client's drafts merged in. */
  value: unknown;
  /** Reopens text that did not parse when the editor last closed. */
  restore?: JsonBuffer;
  /** Called on unmount with the text if it does not parse, else `undefined`. */
  onClose?: (buffer: JsonBuffer | undefined) => void;
  onPatch: (patches: JsonEditPatch[]) => void;
  onValidationChange?: (isValid: boolean) => void;
  /** Who else has each field focused, keyed like the form's fields. */
  fieldFocusMap?: Record<string, AwarenessUser[]>;
  onFieldFocus?: (fieldKey: string | null) => void;
};

/** Edits are sent once typing pauses this long, or when the editor loses focus. */
const COMMIT_DELAY_MS = 400;

type Parsed = { ok: true; value: unknown } | { ok: false; error: string };

const parse = (text: string): Parsed => {
  try {
    return { ok: true, value: JSON.parse(text) };
  } catch (error) {
    return { ok: false, error: (error as Error).message };
  }
};

const stringify = (value: unknown) => JSON.stringify(value ?? {}, null, 2);

/** Both are objects, or both are arrays of one length. */
const sameContainer = (a: unknown, b: unknown) =>
  Array.isArray(a)
    ? Array.isArray(b) && a.length === b.length
    : isPlainObject(a) && isPlainObject(b);

const isPlainObject = (value: unknown): value is Record<string, unknown> =>
  value !== null && typeof value === "object" && !Array.isArray(value);

/**
 * Monaco's JSON schema registry is global, so every mounted editor's schema is
 * kept here and the whole set is re-sent whenever one changes.
 */
const registeredSchemas = new Map<
  string,
  { uri: string; fileMatch: string[]; schema: JSONSchema7 }
>();

const registerSchema = (
  monaco: Monaco,
  modelUri: string,
  schema: JSONSchema7 | undefined,
) => {
  const defaults =
    monaco.json?.jsonDefaults ?? (monaco.languages as any).json?.jsonDefaults;
  if (!defaults) return;

  if (schema) {
    registeredSchemas.set(modelUri, {
      uri: `${modelUri}.schema`,
      fileMatch: [modelUri],
      schema,
    });
  } else {
    registeredSchemas.delete(modelUri);
  }

  defaults.setDiagnosticsOptions({
    validate: true,
    allowComments: false,
    enableSchemaRequest: false,
    schemas: [...registeredSchemas.values()],
  });
};

/**
 * Raw JSON view of an action's params, opened on the defaults-seeded value the
 * form shows and validated as the form validates it. Edits go out after a typing
 * pause as the draft patches `diffParams` makes against the value last sent.
 */
const ParamsJsonEditor: React.FC<Props> = ({
  ref,
  readonly,
  nodeId,
  schema,
  actionName,
  value,
  restore,
  onClose,
  onPatch,
  onValidationChange,
  fieldFocusMap,
  onFieldFocus,
}) => {
  const t = useT();
  const { resolvedTheme } = useTheme();
  const modelUri = `inmemory://flow-params/${nodeId}.json`;

  const node = useMemo(
    () => (schema ? compile(schema, { actionName }) : undefined),
    [schema, actionName],
  );
  const seed = useCallback(
    (raw: unknown) => (node ? applyDefaults(node, raw) : raw) ?? {},
    [node],
  );

  // Defaults are filled in once, here; later store values are tracked raw, so
  // a key deleted anywhere stays deleted in the text.
  const [initial] = useState(() =>
    restore
      ? restore
      : (() => {
          const seeded = seed(value);
          return { text: stringify(seeded), base: seeded, seen: value ?? {} };
        })(),
  );

  const [text, setText] = useState(initial.text);
  const parsed = useMemo(() => parse(text), [text]);

  const textRef = useRef(text);
  const editorRef = useRef<MonacoEditor | null>(null);
  const [editor, setEditor] = useState<MonacoEditor | null>(null);
  const onPatchRef = useRef(onPatch);
  useEffect(() => {
    onPatchRef.current = onPatch;
  }, [onPatch]);
  // What the store is believed to hold; sent edits are diffed against it.
  const baseRef = useRef<unknown>(initial.base);
  // The last raw store value taken in, to diff the next one against.
  const seenRef = useRef<unknown>(initial.seen);
  const timerRef = useRef<ReturnType<typeof setTimeout> | undefined>(undefined);

  const flush = useCallback(() => {
    clearTimeout(timerRef.current);
    timerRef.current = undefined;
    const result = parse(textRef.current);
    if (!result.ok) return;
    // An array the store does not hold at this length is sent whole: patching
    // one element of a default the store lacks would leave holes before it.
    const patches = diffParams(baseRef.current, result.value, (path) => {
      const stored = getAtPath(seenRef.current, path);
      return (
        Array.isArray(stored) &&
        stored.length === (getAtPath(result.value, path) as unknown[]).length
      );
    });
    baseRef.current = result.value;
    if (patches.length > 0) onPatchRef.current(patches);
  }, []);

  const unparsedBuffer = useCallback(
    (): JsonBuffer | undefined =>
      parse(textRef.current).ok
        ? undefined
        : {
            text: textRef.current,
            base: baseRef.current,
            seen: seenRef.current,
          },
    [],
  );

  useImperativeHandle(ref, () => ({ flush, unparsedBuffer }), [
    flush,
    unparsedBuffer,
  ]);

  const onCloseRef = useRef(onClose);
  useEffect(() => {
    onCloseRef.current = onClose;
  }, [onClose]);
  useEffect(
    () => () => {
      flush();
      onCloseRef.current?.(unparsedBuffer());
    },
    [flush, unparsedBuffer],
  );

  const handleChange = useCallback(
    (nextText: string | undefined) => {
      const textValue = nextText ?? "";
      textRef.current = textValue;
      setText(textValue);
      clearTimeout(timerRef.current);
      timerRef.current = setTimeout(flush, COMMIT_DELAY_MS);
    },
    [flush],
  );

  // Takes in collaborators' changes without overwriting edits not yet sent.
  // Text that does not parse is left alone until it does.
  useEffect(() => {
    if (!parsed.ok) return;
    const raw = value ?? {};
    const previous = seenRef.current;
    seenRef.current = raw;
    if (isEqual(previous, raw)) return;

    // Changes are read with defaults filled on both sides, so an arriving value
    // brings its defaults; raw changes cover the rest, such as deletions.
    const rawChanges = diffParams(previous, raw);
    const deletions = rawChanges.filter((patch) => patch.value === undefined);
    const seededRaw = seed(raw);
    const arrivals = rawChanges
      .filter((patch) => patch.value !== undefined)
      .map(({ path }) => ({
        path,
        value: getAtPath(seededRaw, parsePathKey(path)),
      }));
    const within = (outer: string, inner: string) => {
      const a = parsePathKey(outer);
      const b = parsePathKey(inner);
      return a.length <= b.length && a.every((s, i) => s === b[i]);
    };
    const seededChanges = diffParams(seed(previous), seed(raw));
    // An arrival goes in whole when the base lacks a container its finer
    // patches would write into, since they would build it with gaps.
    const whole = arrivals.filter((arrival) => {
      const from = parsePathKey(arrival.path).length;
      return seededChanges.some((patch) => {
        if (patch.path === arrival.path || !within(arrival.path, patch.path)) {
          return false;
        }
        const segments = parsePathKey(patch.path);
        for (let end = from; end < segments.length; end++) {
          const prefix = segments.slice(0, end);
          if (
            !sameContainer(
              getAtPath(baseRef.current, prefix),
              getAtPath(seededRaw, prefix),
            )
          ) {
            return true;
          }
        }
        return false;
      });
    });
    const remote = [
      ...seededChanges.filter(
        (patch) =>
          !deletions.some((deletion) => within(deletion.path, patch.path)) &&
          !whole.some((arrival) => within(arrival.path, patch.path)),
      ),
      ...whole,
      // Where the seeded diff is silent: a value set to its default.
      ...arrivals.filter(
        (arrival) =>
          !seededChanges.some(
            (patch) =>
              within(patch.path, arrival.path) ||
              within(arrival.path, patch.path),
          ),
      ),
      ...deletions,
    ];
    if (remote.length === 0) return;

    const { base, local } = rebaseRemote(baseRef.current, parsed.value, remote);
    baseRef.current = base;
    if (isEqual(local, parsed.value)) return;

    const nextText = stringify(local);
    const model = editorRef.current?.getModel();
    if (!model) {
      textRef.current = nextText;
      setText(nextText);
      return;
    }
    // One edit over just the changed span, so the cursor and undo history
    // outside it are kept; the model's change event updates `text`.
    const {
      start,
      end,
      text: middle,
    } = textReplacement(model.getValue(), nextText);
    const from = model.getPositionAt(start);
    const to = model.getPositionAt(end);
    model.pushEditOperations(
      [],
      [
        {
          range: {
            startLineNumber: from.lineNumber,
            startColumn: from.column,
            endLineNumber: to.lineNumber,
            endColumn: to.column,
          },
          text: middle,
        },
      ],
      () => null,
    );
  }, [value, seed, parsed]);

  const handleMount = useCallback<OnMount>(
    (instance) => {
      editorRef.current = instance;
      setEditor(instance);
      instance.onDidBlurEditorText(flush);
    },
    [flush],
  );

  useJsonPresence({ editor, text, fieldFocusMap, onFieldFocus });

  // A defaulted key left out of the text is valid: Update writes the default.
  const errors = useMemo(() => {
    if (!parsed.ok || !schema) return {};
    const seeded = node ? applyDefaults(node, parsed.value) : parsed.value;
    return validate(schema, seeded === undefined ? {} : seeded);
  }, [parsed, schema, node]);
  const valid = parsed.ok && isValid(errors);

  useEffect(() => {
    onValidationChange?.(valid);
  }, [valid, onValidationChange]);

  const monaco = useMonaco();
  useEffect(() => {
    if (!monaco) return;
    registerSchema(monaco, modelUri, schema);
    return () => registerSchema(monaco, modelUri, undefined);
  }, [monaco, modelUri, schema]);

  // A key with no message is a field left unfilled; the form marks those with
  // an asterisk, so here it gets a line unless a deeper key is listed under it.
  const errorEntries = Object.entries(errors).flatMap(([path, messages]) => {
    if (messages.length > 0) return [[path, messages.join(", ")] as const];
    const prefix = path === "" ? "" : `${path}.`;
    const explained = Object.keys(errors).some(
      (other) => other !== path && other.startsWith(prefix),
    );
    return explained ? [] : [[path, t("Required")] as const];
  });

  return (
    <div className="flex min-h-0 flex-1 flex-col gap-2">
      <div className="min-h-0 flex-1 overflow-hidden rounded border">
        <Editor
          height="100%"
          language="json"
          path={modelUri}
          defaultValue={text}
          onChange={handleChange}
          onMount={handleMount}
          beforeMount={defineMonacoThemes}
          theme={monacoThemeName(resolvedTheme)}
          options={{
            readOnly: readonly,
            minimap: { enabled: false },
            fontSize: 13,
            scrollBeyondLastLine: false,
            automaticLayout: true,
            tabSize: 2,
            wordWrap: "on",
            formatOnPaste: true,
          }}
        />
      </div>
      {(!parsed.ok || errorEntries.length > 0) && (
        <div className="max-h-24 shrink-0 overflow-auto rounded border border-destructive/50 px-2 py-1 text-xs text-destructive">
          {!parsed.ok ? (
            <p>
              {t("Invalid JSON")}: {parsed.error}
            </p>
          ) : (
            errorEntries.map(([path, message]) => (
              <p key={path}>
                <span className="font-mono">{path || t("(root)")}</span>:{" "}
                {message}
              </p>
            ))
          )}
        </div>
      )}
    </div>
  );
};

export default ParamsJsonEditor;
