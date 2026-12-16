import { act, fireEvent, render, screen } from "@testing-library/react";
import type { JSONSchema7 } from "json-schema";
import { createRef } from "react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import ParamsJsonEditor from "./ParamsJsonEditor";
import type { ParamsJsonEditorHandle } from "./ParamsJsonEditor";

// Stands in for Monaco without a model, so changes from elsewhere reach the
// text through `defaultValue`.
vi.mock("@monaco-editor/react", () => ({
  useMonaco: () => null,
  Editor: ({
    defaultValue,
    onChange,
  }: {
    defaultValue: string;
    onChange: (next: string) => void;
  }) => (
    <textarea
      aria-label="editor"
      value={defaultValue}
      onChange={(event) => onChange(event.target.value)}
      onBlur={() => undefined}
    />
  ),
}));

const schema: JSONSchema7 = {
  type: "object",
  properties: {
    name: { type: "string", default: "untitled" },
    count: { type: "number" },
  },
};

const setup = (value: unknown = {}) => {
  const onPatch = vi.fn();
  const ref = createRef<ParamsJsonEditorHandle>();
  const props = { nodeId: "n1", schema, value, onPatch, ref };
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

  it("takes in a collaborator's change without losing an unsent edit", () => {
    const { editor, onPatch, type, rerender } = setup({ count: 1 });
    type({ name: "mine", count: 1 });
    rerender({ name: "theirs", count: 7 });
    expect(read(editor)).toEqual({ name: "mine", count: 7 });

    act(() => vi.advanceTimersByTime(400));
    expect(onPatch).toHaveBeenCalledWith([{ path: "name", value: "mine" }]);
  });
});
