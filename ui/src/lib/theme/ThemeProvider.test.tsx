import { act, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, test, vi } from "vitest";

import { ThemeProvider, useTheme } from "./ThemeProvider";

const Shown = () => {
  const { theme, resolvedTheme } = useTheme();
  return <span>{`${theme} as ${resolvedTheme}`}</span>;
};

/** An OS colour scheme a test can change, as `matchMedia` reports it. */
const stubSystemScheme = (dark: boolean) => {
  const listeners = new Set<() => void>();
  const query = {
    get matches() {
      return dark;
    },
    addEventListener: (_: string, listener: () => void) =>
      listeners.add(listener),
    removeEventListener: (_: string, listener: () => void) =>
      listeners.delete(listener),
  };
  vi.stubGlobal("matchMedia", () => query);
  return (nowDark: boolean) => {
    dark = nowDark;
    for (const listener of listeners) listener();
  };
};

const setup = (defaultTheme: "system" | "midnight") =>
  render(
    <ThemeProvider defaultTheme={defaultTheme} storageKey="theme-test">
      <Shown />
    </ThemeProvider>,
  );

afterEach(() => {
  vi.unstubAllGlobals();
  localStorage.removeItem("theme-test");
});

describe("ThemeProvider", () => {
  test("resolves the system theme to the OS's scheme, and follows it", () => {
    const setSystemDark = stubSystemScheme(false);
    setup("system");
    expect(screen.getByText("system as light")).toBeInTheDocument();
    expect(document.documentElement).toHaveAttribute("data-theme", "light");

    act(() => setSystemDark(true));
    expect(screen.getByText("system as dark")).toBeInTheDocument();
    expect(document.documentElement).toHaveAttribute("data-theme", "dark");
  });

  test("resolves any other theme to itself", () => {
    setup("midnight");
    expect(screen.getByText("midnight as midnight")).toBeInTheDocument();
    expect(document.documentElement).toHaveAttribute("data-theme", "midnight");
  });

  test("marks every theme but light as dark, for the `dark:` variant", () => {
    const setSystemDark = stubSystemScheme(false);
    setup("system");
    expect(document.documentElement.className).toBe("light");

    act(() => setSystemDark(true));
    expect(document.documentElement.className).toBe("dark");
  });

  test("marks a dark custom theme with both its own class and `dark`", () => {
    setup("midnight");
    expect(document.documentElement).toHaveClass("midnight", "dark");
    expect(document.documentElement).not.toHaveClass("light");
  });
});
