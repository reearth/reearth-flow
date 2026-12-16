import type { Monaco } from "@monaco-editor/react";

import type { ResolvedTheme } from "./ThemeProvider";

type Palette = {
  base: "vs" | "vs-dark";
  background: string;
  foreground: string;
  muted: string;
  border: string;
  selection: string;
  cursor: string;
  key: string;
  string: string;
  number: string;
  keyword: string;
  error: string;
};

// Surface colours are the hex equivalents of each theme's `--card`,
// `--card-foreground`, `--muted-foreground`, `--border` and `--accent` in index.css.
const palettes: Record<ResolvedTheme, Palette> = {
  light: {
    base: "vs",
    background: "#f3f5f7",
    foreground: "#202126",
    muted: "#53555b",
    border: "#c1c4c9",
    selection: "#cbcdda",
    cursor: "#202126",
    key: "#3b5bdb",
    string: "#2b8a3e",
    number: "#c2410c",
    keyword: "#9c36b5",
    error: "#ee343b",
  },
  dark: {
    base: "vs-dark",
    background: "#1c1d1e",
    foreground: "#f4f5f6",
    muted: "#97989c",
    border: "#414246",
    selection: "#414247",
    cursor: "#f4f5f6",
    key: "#8ab4f8",
    string: "#a8d8a0",
    number: "#f5b47a",
    keyword: "#d0a2f7",
    error: "#ee343b",
  },
  midnight: {
    base: "vs-dark",
    background: "#101116",
    foreground: "#e3e5e8",
    muted: "#8d8f94",
    border: "#27292f",
    selection: "#2c2d38",
    cursor: "#e3e5e8",
    key: "#82aaff",
    string: "#9ece6a",
    number: "#ff9e64",
    keyword: "#bb9af7",
    error: "#ee343b",
  },
  synthwave: {
    base: "vs-dark",
    background: "#1f2030",
    foreground: "#e7e1f6",
    muted: "#a09bac",
    border: "#404272",
    selection: "#404272",
    cursor: "#b24dc8",
    key: "#00d8db",
    string: "#ff8bdf",
    number: "#fede5d",
    keyword: "#f97e72",
    error: "#ee343b",
  },
  terminal: {
    base: "vs-dark",
    background: "#080d08",
    foreground: "#6bc670",
    muted: "#3e8343",
    border: "#232c23",
    selection: "#263126",
    cursor: "#6bef75",
    key: "#6bef75",
    string: "#6bc670",
    number: "#b5f2a0",
    keyword: "#d4f7c8",
    error: "#c53637",
  },
};

const strip = (hex: string) => hex.slice(1);

export const monacoThemeName = (theme: ResolvedTheme) => `flow-${theme}`;

/** Registers a Monaco theme for every app theme; safe to call repeatedly. */
export const defineMonacoThemes = (monaco: Monaco) => {
  for (const [theme, p] of Object.entries(palettes) as [
    ResolvedTheme,
    Palette,
  ][]) {
    monaco.editor.defineTheme(monacoThemeName(theme), {
      base: p.base,
      inherit: true,
      rules: [
        { token: "", foreground: strip(p.foreground) },
        { token: "string.key.json", foreground: strip(p.key) },
        { token: "string.value.json", foreground: strip(p.string) },
        { token: "number", foreground: strip(p.number) },
        { token: "keyword", foreground: strip(p.keyword) },
        { token: "delimiter", foreground: strip(p.muted) },
        { token: "comment", foreground: strip(p.muted), fontStyle: "italic" },
      ],
      colors: {
        "editor.background": p.background,
        "editor.foreground": p.foreground,
        "editorLineNumber.foreground": p.muted,
        "editorLineNumber.activeForeground": p.foreground,
        "editorCursor.foreground": p.cursor,
        "editor.selectionBackground": p.selection,
        "editor.inactiveSelectionBackground": `${p.selection}99`,
        "editor.lineHighlightBackground": `${p.selection}55`,
        "editor.lineHighlightBorder": "#00000000",
        "editorIndentGuide.background1": p.border,
        "editorWidget.background": p.background,
        "editorWidget.border": p.border,
        "editorSuggestWidget.background": p.background,
        "editorSuggestWidget.border": p.border,
        "editorSuggestWidget.selectedBackground": p.selection,
        "editorHoverWidget.background": p.background,
        "editorHoverWidget.border": p.border,
        "editorError.foreground": p.error,
        "scrollbarSlider.background": `${p.border}88`,
        "scrollbarSlider.hoverBackground": `${p.border}cc`,
        "scrollbarSlider.activeBackground": p.border,
      },
    });
  }
};
