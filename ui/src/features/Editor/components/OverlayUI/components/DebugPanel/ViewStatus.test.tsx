import { act, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, test, vi } from "vitest";

import { Rendering, SHOW_ELAPSED_AFTER_MS } from "./ViewStatus";

const HINT = /usually takes a few seconds/;

beforeEach(() => {
  vi.useFakeTimers();
});

afterEach(() => {
  vi.useRealTimers();
});

describe("Rendering", () => {
  test("a quick render shows only the message, then the time and hint once it runs long", () => {
    render(<Rendering message="Rendering the map…" startedAt={Date.now()} />);

    expect(screen.getByText("Rendering the map…")).toBeInTheDocument();
    expect(screen.queryByText(HINT)).not.toBeInTheDocument();
    expect(screen.queryByText(/^\d+:\d\d$/)).not.toBeInTheDocument();

    act(() => {
      vi.advanceTimersByTime(SHOW_ELAPSED_AFTER_MS);
    });

    expect(screen.getByText("0:05")).toBeInTheDocument();
    expect(screen.getByText(HINT)).toBeInTheDocument();
  });

  test("a render that started long before it was opened shows its time at once", () => {
    render(
      <Rendering
        message="Rendering the map…"
        startedAt={Date.now() - 65_000}
      />,
    );

    expect(screen.getByText("1:05")).toBeInTheDocument();
    expect(screen.getByText(HINT)).toBeInTheDocument();
  });

  test("without a start time, the hint still appears once the render runs long", () => {
    render(<Rendering message="Rendering the map…" />);

    expect(screen.queryByText(HINT)).not.toBeInTheDocument();

    act(() => {
      vi.advanceTimersByTime(SHOW_ELAPSED_AFTER_MS);
    });

    expect(screen.getByText(HINT)).toBeInTheDocument();
    expect(screen.queryByText(/^\d+:\d\d$/)).not.toBeInTheDocument();
  });
});
