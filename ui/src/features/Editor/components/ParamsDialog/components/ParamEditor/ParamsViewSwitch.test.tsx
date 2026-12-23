import { fireEvent, render, screen } from "@testing-library/react";
import { useState } from "react";
import { describe, expect, it } from "vitest";

import ParamsViewSwitch from "./ParamsViewSwitch";
import type { ParamsView } from "./ParamsViewSwitch";

const Harness = () => {
  const [view, setView] = useState<ParamsView>("form");
  return <ParamsViewSwitch value={view} onChange={setView} />;
};

describe("ParamsViewSwitch", () => {
  it("is one tab stop, on the checked option", () => {
    render(<Harness />);
    const [form, json] = screen.getAllByRole("radio");
    expect(form).toHaveAttribute("tabindex", "0");
    expect(json).toHaveAttribute("tabindex", "-1");
  });

  it("moves the choice and focus with the arrow keys, wrapping around", () => {
    render(<Harness />);
    const [form, json] = screen.getAllByRole("radio");
    form.focus();

    fireEvent.keyDown(form, { key: "ArrowRight" });
    expect(json).toHaveAttribute("aria-checked", "true");
    expect(json).toHaveFocus();

    fireEvent.keyDown(json, { key: "ArrowRight" });
    expect(form).toHaveAttribute("aria-checked", "true");
    expect(form).toHaveFocus();
  });
});
