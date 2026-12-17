/**
 * The rich-text field is the one place a remote edit can be dropped: applying
 * incoming content under the caret would move it mid-sentence, so an update
 * that lands while the editor has focus is deliberately skipped. It then has to
 * be applied on blur — without that the collaborator's text was never shown,
 * and the next local keystroke wrote over it.
 */
import { render, fireEvent } from "@testing-library/react";
import Quill from "quill";
import { describe, expect, it, vi } from "vitest";

import { SchemaForm } from "../index";

const schema = {
  type: "object",
  properties: {
    content: { type: "string", format: "wysiwyg", title: "Content" },
  },
} as never;

const editorBody = (container: HTMLElement) =>
  container.querySelector(".ql-editor") as HTMLElement;

const editorQuill = (container: HTMLElement) =>
  Quill.find(container.querySelector(".ql-container") as Node) as Quill;

const renderField = (value: string) => {
  const onChange = vi.fn();
  const view = render(
    <SchemaForm
      schema={schema}
      defaultFormData={{ content: value }}
      onChange={onChange}
    />,
  );
  return { onChange, ...view };
};

describe("WysiwygField", () => {
  it("shows the value it is given", () => {
    const { container } = renderField("<p>hello</p>");
    expect(editorBody(container).textContent).toContain("hello");
  });

  it("applies an update that arrived while it had focus, once it blurs", () => {
    const { container, rerender } = renderField("<p>mine</p>");
    const body = editorBody(container);

    fireEvent.focus(body);
    // A collaborator's edit lands while the caret is in the editor.
    rerender(
      <SchemaForm
        schema={schema}
        defaultFormData={{ content: "<p>theirs</p>" }}
        onChange={() => {}}
      />,
    );
    expect(body.textContent).toContain("mine");

    fireEvent.blur(body);
    expect(editorBody(container).textContent).toContain("theirs");
  });

  it("leaves the editor alone when the value has not moved", () => {
    const { container } = renderField("<p>same</p>");
    const body = editorBody(container);

    fireEvent.focus(body);
    fireEvent.blur(body);

    expect(body.textContent).toContain("same");
  });

  it("stores a sanitized copy of Quill's HTML export", () => {
    const exported = vi
      .spyOn(Quill.prototype, "getSemanticHTML")
      .mockReturnValue('<p>hi</p><img src="x" onerror="alert(1)">');
    try {
      const { container, onChange } = renderField("<p>hi</p>");
      editorQuill(container).insertText(0, "!", Quill.sources.USER);

      const stored = onChange.mock.lastCall?.[0]?.content;
      expect(stored).toContain("<p>hi</p>");
      expect(stored).not.toContain("onerror");
    } finally {
      exported.mockRestore();
    }
  });

  it("keeps formatting and links through sanitizing", () => {
    const { container, onChange } = renderField(
      '<p><strong>bold</strong> <span style="color: rgb(230, 0, 0);">red</span> <a href="https://example.com" target="_blank">link</a></p><ul><li>item</li></ul>',
    );
    editorQuill(container).insertText(0, "first\n", Quill.sources.USER);

    const stored: string = onChange.mock.lastCall?.[0]?.content;
    expect(stored).toContain("<strong>bold</strong>");
    expect(stored).toContain("color: rgb(230, 0, 0)");
    expect(stored).toContain('href="https://example.com"');
    expect(stored).toContain('target="_blank"');
    expect(stored).toContain('rel="noopener noreferrer"');
    expect(stored).toContain("<li>item</li>");
  });

  it("does not reset the editor when the value matches what it stored", () => {
    const { container, onChange, rerender } = renderField("<p>hi</p>");
    const quill = editorQuill(container);
    quill.insertText(2, " there", Quill.sources.USER);
    const stored = onChange.mock.lastCall?.[0]?.content;
    const setContents = vi.spyOn(quill, "setContents");

    rerender(
      <SchemaForm
        schema={schema}
        defaultFormData={{ content: stored }}
        onChange={onChange}
      />,
    );

    expect(setContents).not.toHaveBeenCalled();
  });

  it("removes the key when the editor is cleared", () => {
    const { container, onChange } = renderField("<p>hello</p>");
    const quill = editorQuill(container);
    quill.deleteText(0, quill.getLength(), Quill.sources.USER);

    const data = onChange.mock.lastCall?.[0] as Record<string, unknown>;
    expect("content" in data).toBe(false);
  });

  it("does not reset an empty editor for an empty value", () => {
    const setContents = vi.spyOn(Quill.prototype, "setContents");
    try {
      renderField("");
      // Quill's constructor calls setContents itself; the field's sync is silent.
      const syncs = setContents.mock.calls.filter(
        ([, source]) => source === Quill.sources.SILENT,
      );
      expect(syncs).toHaveLength(0);
    } finally {
      setContents.mockRestore();
    }
  });

  it("offers a swatch that clears the text background", () => {
    const { container } = renderField("<p>hello</p>");
    const items = container.querySelectorAll(".ql-background .ql-picker-item");
    expect(items[0].hasAttribute("data-value")).toBe(false);
    expect(items[0].getAttribute("aria-label")).toBe("No background");
    expect(
      Array.from(items).filter((item) => !item.hasAttribute("data-value")),
    ).toHaveLength(1);
  });
});
