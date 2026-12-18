import type { OnMount } from "@monaco-editor/react";
import { useEffect, useRef } from "react";

import { parsePathKey } from "@flow/lib/schemaForm";
import type { AwarenessUser } from "@flow/types";

import {
  locateField,
  pathKeyAtOffset,
  scanJsonLocations,
} from "../../utils/jsonLocations";

type MonacoEditor = Parameters<OnMount>[0];

type Options = {
  editor: MonacoEditor | null;
  text: string;
  fieldFocusMap?: Record<string, AwarenessUser[]>;
  onFieldFocus?: (fieldKey: string | null) => void;
};

/** A colour from another client goes into a stylesheet only if it is one. */
const safeColor = (color: unknown): color is string =>
  typeof color === "string" &&
  /^[#\w\s(),.%-]+$/.test(color) &&
  typeof CSS !== "undefined" &&
  CSS.supports?.("color", color) === true;

const presenceRules = (fieldFocusMap: Record<string, AwarenessUser[]>) => {
  const rules = new Map<number, string>();
  for (const users of Object.values(fieldFocusMap)) {
    for (const { clientId, color } of users) {
      if (!Number.isInteger(clientId) || !safeColor(color)) continue;
      rules.set(
        clientId,
        `.flow-presence-line-${clientId}{background-color:color-mix(in srgb,${color} 14%,transparent)}` +
          `.flow-presence-gutter-${clientId}{border-left:3px solid ${color};margin-left:3px}` +
          `.flow-presence-label-${clientId}{color:${color};font-style:italic;opacity:.85}`,
      );
    }
  }
  return [...rules.values()].join("\n");
};

/** Who has which field, ignoring changes to anything else about the users. */
const focusKey = (fieldFocusMap: Record<string, AwarenessUser[]> | undefined) =>
  JSON.stringify(
    Object.entries(fieldFocusMap ?? {})
      .map(([key, users]) => [key, users.map((user) => user.clientId).sort()])
      .sort(([a], [b]) => (String(a) < String(b) ? -1 : 1)),
  );

/**
 * Field presence for the JSON editor, in the same keys the form uses: the
 * field under the cursor is broadcast as focused, and every field another
 * user has focused is highlighted with their colour and name.
 */
export const useJsonPresence = ({
  editor,
  text,
  fieldFocusMap,
  onFieldFocus,
}: Options) => {
  const onFieldFocusRef = useRef(onFieldFocus);
  useEffect(() => {
    onFieldFocusRef.current = onFieldFocus;
  }, [onFieldFocus]);

  // Broadcast the field under the cursor while the editor has focus. Text that
  // does not parse keeps the last field reported.
  useEffect(() => {
    if (!editor) return;
    let reported: string | null = null;
    const report = (key: string | null) => {
      if (key === reported) return;
      reported = key;
      onFieldFocusRef.current?.(key);
    };
    const reportCursor = () => {
      const model = editor.getModel();
      const position = editor.getPosition();
      if (!model || !position) return;
      const locations = scanJsonLocations(model.getValue());
      if (!locations) return;
      report(pathKeyAtOffset(locations, model.getOffsetAt(position)));
    };

    const subscriptions = [
      editor.onDidChangeCursorPosition(() => {
        if (editor.hasTextFocus()) reportCursor();
      }),
      editor.onDidFocusEditorText(reportCursor),
      editor.onDidBlurEditorText(() => report(null)),
    ];
    return () => {
      subscriptions.forEach((subscription) => subscription.dispose());
      report(null);
    };
  }, [editor]);

  const styleRef = useRef<HTMLStyleElement | null>(null);
  useEffect(() => {
    const style = document.createElement("style");
    document.head.appendChild(style);
    styleRef.current = style;
    return () => {
      style.remove();
      styleRef.current = null;
    };
  }, []);

  useEffect(() => {
    if (styleRef.current) {
      styleRef.current.textContent = presenceRules(fieldFocusMap ?? {});
    }
  }, [fieldFocusMap]);

  const decorationsRef = useRef<ReturnType<
    MonacoEditor["createDecorationsCollection"]
  > | null>(null);

  useEffect(() => {
    if (!editor) return;
    const collection = editor.createDecorationsCollection();
    decorationsRef.current = collection;
    return () => {
      collection.clear();
      decorationsRef.current = null;
    };
  }, [editor]);

  // The focus map the current highlights were placed from.
  const placedFocusRef = useRef<string | undefined>(undefined);

  // Re-placed on every text change, so a highlight follows its field as lines
  // move. Fields are matched by path, which keeps them right across edits.
  useEffect(() => {
    const model = editor?.getModel();
    const collection = decorationsRef.current;
    if (!model || !collection) return;

    const locations = scanJsonLocations(text);
    if (!locations) {
      // Monaco keeps existing highlights on their text while it is mid-edit,
      // but a focus that moved meanwhile cannot be placed, so drop them all.
      if (placedFocusRef.current !== focusKey(fieldFocusMap)) {
        collection.clear();
        placedFocusRef.current = undefined;
      }
      return;
    }
    placedFocusRef.current = focusKey(fieldFocusMap);

    const decorations = Object.entries(fieldFocusMap ?? {}).flatMap(
      ([key, users]) => {
        const [first] = users;
        if (!first) return [];
        const location = locateField(locations, parsePathKey(key));
        if (!location) return [];

        const start = model.getPositionAt(location.start);
        const end = model.getPositionAt(location.end);
        const names = users.map((user) => user.userName).join(", ");
        const id = first.clientId;
        const endColumn = model.getLineMaxColumn(start.lineNumber);
        return [
          {
            range: {
              startLineNumber: start.lineNumber,
              startColumn: 1,
              endLineNumber: end.lineNumber,
              endColumn: 1,
            },
            options: {
              isWholeLine: true,
              className: `flow-presence-line-${id}`,
              linesDecorationsClassName: `flow-presence-gutter-${id}`,
              hoverMessage: { value: names },
            },
          },
          {
            range: {
              startLineNumber: start.lineNumber,
              startColumn: endColumn,
              endLineNumber: start.lineNumber,
              endColumn,
            },
            options: {
              after: {
                content: `  ${names}`,
                inlineClassName: `flow-presence-label-${id}`,
              },
            },
          },
        ];
      },
    );
    collection.set(decorations);
  }, [editor, text, fieldFocusMap]);
};
