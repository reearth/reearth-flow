import { act, fireEvent, render, screen } from "@testing-library/react";
import type { JSONSchema7 } from "json-schema";
import { createRef } from "react";
import type * as ReactModule from "react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import ParamsJsonEditor from "./ParamsJsonEditor";
import type { JsonBuffer, ParamsJsonEditorHandle } from "./ParamsJsonEditor";

// Stands in for Monaco with a model, so changes from elsewhere go through
// `pushEditOperations` and come back as change events, as they do in Monaco.
vi.mock("@monaco-editor/react", async () => {
  const { useEffect, useMemo, useRef, useState } =
    await vi.importActual<typeof ReactModule>("react");

  type Position = { lineNumber: number; column: number };
  type Range = {
    startLineNumber: number;
    startColumn: number;
    endLineNumber: number;
    endColumn: number;
  };

  const offsetAt = (text: string, { lineNumber, column }: Position) =>
    text
      .split("\n")
      .slice(0, lineNumber - 1)
      .reduce((sum, line) => sum + line.length + 1, 0) +
    column -
    1;

  const Editor = ({
    defaultValue,
    onChange,
    onMount,
  }: {
    defaultValue: string;
    onChange: (next: string) => void;
    onMount?: (editor: unknown, monaco: unknown) => void;
  }) => {
    const [text, setText] = useState(defaultValue);
    const textRef = useRef(defaultValue);
    const onChangeRef = useRef(onChange);
    useEffect(() => {
      onChangeRef.current = onChange;
    }, [onChange]);

    const editor = useMemo(() => {
      const write = (next: string) => {
        textRef.current = next;
        setText(next);
        onChangeRef.current(next);
      };
      const model = {
        getValue: () => textRef.current,
        getPositionAt: (offset: number): Position => {
          const lines = textRef.current.slice(0, offset).split("\n");
          return {
            lineNumber: lines.length,
            column: (lines.at(-1)?.length ?? 0) + 1,
          };
        },
        getOffsetAt: (position: Position) =>
          offsetAt(textRef.current, position),
        getLineMaxColumn: (line: number) =>
          (textRef.current.split("\n")[line - 1]?.length ?? 0) + 1,
        pushEditOperations: (
          _selections: unknown,
          edits: { range: Range; text: string }[],
        ) => {
          let next = textRef.current;
          for (const { range, text: inserted } of edits) {
            const start = offsetAt(next, {
              lineNumber: range.startLineNumber,
              column: range.startColumn,
            });
            const end = offsetAt(next, {
              lineNumber: range.endLineNumber,
              column: range.endColumn,
            });
            next = next.slice(0, start) + inserted + next.slice(end);
          }
          model.edits += 1;
          write(next);
          return null;
        },
        edits: 0,
      };
      const subscription = () => ({ dispose: () => undefined });
      return {
        model,
        write,
        getModel: () => model,
        getPosition: () => null,
        hasTextFocus: () => false,
        onDidChangeCursorPosition: subscription,
        onDidFocusEditorText: subscription,
        onDidBlurEditorText: subscription,
        createDecorationsCollection: () => ({
          set: () => undefined,
          clear: () => undefined,
        }),
      };
    }, []);

    useEffect(() => {
      onMount?.(editor, {});
      // Monaco calls onMount once, when the editor is created.
      // eslint-disable-next-line react-hooks/exhaustive-deps
    }, []);

    return (
      <textarea
        aria-label="editor"
        data-edits={editor.model.edits}
        value={text}
        onChange={(event) => editor.write(event.target.value)}
      />
    );
  };

  return { useMonaco: () => null, Editor };
});

const schema: JSONSchema7 = {
  type: "object",
  properties: {
    name: { type: "string", default: "untitled" },
    count: { type: "number" },
  },
};

const setup = (value: unknown = {}, restore?: JsonBuffer) => {
  const onPatch = vi.fn();
  const ref = createRef<ParamsJsonEditorHandle>();
  const props = {
    nodeId: "6f1c2a4e-3b7d-4e9a-8c21-5d0f9b3e7a11",
    schema,
    value,
    onPatch,
    ref,
    restore,
  };
  const view = render(<ParamsJsonEditor {...props} />);
  const editor = screen.getByLabelText<HTMLTextAreaElement>("editor");
  const type = (next: unknown) =>
    fireEvent.change(editor, { target: { value: JSON.stringify(next) } });
  const rerender = (nextValue: unknown) =>
    view.rerender(<ParamsJsonEditor {...props} value={nextValue} />);
  return { onPatch, ref, editor, type, rerender, view };
};

const read = (editor: HTMLTextAreaElement) => JSON.parse(editor.value);

beforeEach(() => vi.useFakeTimers());
afterEach(() => vi.useRealTimers());

describe("ParamsJsonEditor", () => {
  it("opens with the schema's defaults filled in", () => {
    const { editor } = setup({ count: 1 });
    expect(read(editor)).toEqual({ name: "untitled", count: 1 });
  });

  it("sends nothing until typing pauses, then only the net change", () => {
    const { onPatch, type } = setup({ count: 1 });
    type({ name: "untitled", count: 2 });
    type({ name: "untitled", count: 23 });
    expect(onPatch).not.toHaveBeenCalled();

    act(() => vi.advanceTimersByTime(400));
    expect(onPatch).toHaveBeenCalledTimes(1);
    expect(onPatch).toHaveBeenCalledWith([{ path: "count", value: 23 }]);
  });

  it("never sends the keys a key passes through while being renamed", () => {
    const { onPatch, type } = setup({ count: 1 });
    type({ name: "untitled", c: 1 });
    type({ name: "untitled", co: 1 });
    type({ name: "untitled", total: 1 });
    act(() => vi.advanceTimersByTime(400));
    expect(onPatch).toHaveBeenCalledWith([
      { path: "count", value: undefined },
      { path: "total", value: 1 },
    ]);
  });

  it("sends a waiting edit at once when flushed", () => {
    const { onPatch, ref, type } = setup({ count: 1 });
    type({ name: "untitled", count: 2 });
    act(() => ref.current?.flush());
    expect(onPatch).toHaveBeenCalledWith([{ path: "count", value: 2 }]);
  });

  it("sends a waiting edit when it unmounts", () => {
    const { onPatch, type, view } = setup({ count: 1 });
    type({ name: "untitled", count: 2 });
    view.unmount();
    expect(onPatch).toHaveBeenCalledWith([{ path: "count", value: 2 }]);
  });

  it("does not bring back a deleted default", () => {
    const { editor, onPatch, type, rerender } = setup({ count: 1 });
    type({ count: 1 });
    act(() => vi.advanceTimersByTime(400));
    expect(onPatch).toHaveBeenCalledWith([{ path: "name", value: undefined }]);

    // The store echoes the deletion; the editor fills defaults only on open.
    rerender({ count: 1 });
    expect(read(editor)).toEqual({ count: 1 });
  });

  it("shows a field deleted elsewhere as deleted, even one with a default", () => {
    const { editor, rerender } = setup({ name: "custom", count: 1 });
    rerender({ count: 1 });
    expect(read(editor)).toEqual({ count: 1 });
  });

  it("shows a collaborator setting a locally deleted key back to its default", () => {
    const { editor, type, rerender } = setup({ count: 1 });
    type({ count: 1 });
    act(() => vi.advanceTimersByTime(400));
    expect(read(editor)).toEqual({ count: 1 });

    rerender({ count: 1, name: "untitled" });
    expect(read(editor)).toEqual({ count: 1, name: "untitled" });
  });

  it("sends a default array the store lacks whole, not one element of it", () => {
    const onPatch = vi.fn();
    render(
      <ParamsJsonEditor
        nodeId="5a7d2c9e-4b1f-4e83-9c6a-0d8f2b7e1c55"
        schema={{
          type: "object",
          properties: {
            list: {
              type: "array",
              items: { type: "string" },
              default: ["a", "b"],
            },
          },
        }}
        value={{}}
        onPatch={onPatch}
      />,
    );
    fireEvent.change(screen.getByLabelText("editor"), {
      target: { value: JSON.stringify({ list: ["a", "B"] }) },
    });
    act(() => vi.advanceTimersByTime(400));
    expect(onPatch).toHaveBeenCalledWith([{ path: "list", value: ["a", "B"] }]);
  });

  it("sends one element of an array the store holds", () => {
    const onPatch = vi.fn();
    render(
      <ParamsJsonEditor
        nodeId="7e4b9a1c-2d6f-4c58-b3e0-9a1d5f8c2e66"
        value={{ list: ["a", "b"] }}
        onPatch={onPatch}
      />,
    );
    fireEvent.change(screen.getByLabelText("editor"), {
      target: { value: JSON.stringify({ list: ["a", "B"] }) },
    });
    act(() => vi.advanceTimersByTime(400));
    expect(onPatch).toHaveBeenCalledWith([{ path: "list.1", value: "B" }]);
  });

  it("takes in a collaborator's array whole where this client's base has none", () => {
    const listSchema: JSONSchema7 = {
      type: "object",
      properties: {
        list: { type: "array", items: { type: "string" }, default: ["a", "b"] },
      },
    };
    const props = {
      nodeId: "3c8e1f6a-9b2d-4a75-8e04-6d1b9f3a7c77",
      schema: listSchema,
      onPatch: vi.fn(),
    };
    const view = render(<ParamsJsonEditor {...props} value={{}} />);
    const editor = screen.getByLabelText<HTMLTextAreaElement>("editor");
    fireEvent.change(editor, { target: { value: "{}" } });
    act(() => vi.advanceTimersByTime(400));

    view.rerender(<ParamsJsonEditor {...props} value={{ list: ["a", "Y"] }} />);
    expect(read(editor)).toEqual({ list: ["a", "Y"] });
  });

  it("takes in a nested array whole where this client's base lacks it", () => {
    const nestedSchema: JSONSchema7 = {
      type: "object",
      properties: {
        obj: {
          type: "object",
          properties: {
            list: {
              type: "array",
              items: { type: "string" },
              default: ["a", "b"],
            },
          },
        },
      },
    };
    const props = {
      nodeId: "8b2f6d4a-1e9c-4a37-b5d8-2c7e0f9a6b88",
      schema: nestedSchema,
      onPatch: vi.fn(),
    };
    const view = render(<ParamsJsonEditor {...props} value={{}} />);
    const editor = screen.getByLabelText<HTMLTextAreaElement>("editor");
    fireEvent.change(editor, { target: { value: '{"obj": {}}' } });
    act(() => vi.advanceTimersByTime(400));

    view.rerender(
      <ParamsJsonEditor {...props} value={{ obj: { list: ["a", "Y"] } }} />,
    );
    expect(read(editor)).toEqual({ obj: { list: ["a", "Y"] } });
  });

  it("applies a collaborator's change as an edit to the model", () => {
    const { editor, rerender } = setup({ count: 1 });
    rerender({ count: 2 });
    expect(read(editor)).toEqual({ name: "untitled", count: 2 });
    expect(editor.dataset.edits).toBe("1");
  });

  it("lists a required field left out, which has no message of its own", () => {
    render(
      <ParamsJsonEditor
        nodeId="0b9e4d72-1c5a-4f38-9e6d-2a7c8f1b4d22"
        schema={{ ...schema, required: ["count"] }}
        value={{}}
        onPatch={vi.fn()}
      />,
    );
    expect(screen.getByText("count")).toBeInTheDocument();
    expect(screen.getByText(/Required/)).toBeInTheDocument();
  });

  it("accepts a required key with a default left out, as the form and Update do", () => {
    const onValidationChange = vi.fn();
    render(
      <ParamsJsonEditor
        nodeId="c2e8b1d4-7a9f-4365-b8d0-1f6a3e9c5b44"
        schema={{ ...schema, required: ["name"] }}
        value={{ count: 1 }}
        onPatch={vi.fn()}
        onValidationChange={onValidationChange}
      />,
    );
    fireEvent.change(screen.getByLabelText("editor"), {
      target: { value: '{"count": 1}' },
    });
    expect(screen.queryByText(/Required/)).not.toBeInTheDocument();
    expect(onValidationChange).toHaveBeenLastCalledWith(true);
  });

  it("reopens unparsed text and hands it back while it still does not parse", () => {
    const buffer = {
      text: '{"count": ',
      base: { count: 1 },
      seen: { count: 1 },
    };
    const { editor, ref } = setup({ count: 1 }, buffer);
    expect(editor.value).toBe(buffer.text);
    expect(ref.current?.unparsedBuffer()).toEqual(buffer);
  });

  it("hands back unparsed text when it closes, and nothing once it parses", () => {
    const onClose = vi.fn();
    const props = {
      nodeId: "9d3a7f15-6e2b-48c4-a1f9-7b5e0c2d8f33",
      schema,
      value: {},
      onPatch: vi.fn(),
      onClose,
    };
    const first = render(<ParamsJsonEditor {...props} />);
    fireEvent.change(screen.getByLabelText("editor"), {
      target: { value: '{"count": ' },
    });
    first.unmount();
    expect(onClose).toHaveBeenLastCalledWith(
      expect.objectContaining({ text: '{"count": ' }),
    );

    const second = render(
      <ParamsJsonEditor {...props} restore={onClose.mock.lastCall?.[0]} />,
    );
    fireEvent.change(screen.getByLabelText("editor"), {
      target: { value: '{"count": 3}' },
    });
    second.unmount();
    expect(onClose).toHaveBeenLastCalledWith(undefined);
    expect(props.onPatch).toHaveBeenCalledWith([
      { path: "name", value: undefined },
      { path: "count", value: 3 },
    ]);
  });

  it("takes in a collaborator's change without losing an unsent edit", () => {
    const { editor, onPatch, type, rerender } = setup({ count: 1 });
    type({ name: "mine", count: 1 });
    rerender({ name: "theirs", count: 7 });
    expect(read(editor)).toEqual({ name: "mine", count: 7 });

    act(() => vi.advanceTimersByTime(400));
    expect(onPatch).toHaveBeenCalledWith([{ path: "name", value: "mine" }]);
  });
});
