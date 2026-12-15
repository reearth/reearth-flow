import { createContext, useContext, useEffect, useState } from "react";

export const themes = [
  "light",
  "dark",
  "midnight",
  "synthwave",
  "terminal",
  "system",
] as const;

export type Theme = (typeof themes)[number];

// TODO: Should be 'system' once the light mode is fixed
export const DEFAULT_THEME: Theme = "dark";

export const THEME_LABELS: Record<Exclude<Theme, "system">, string> = {
  light: "Light",
  dark: "Dark",
  midnight: "Midnight",
  synthwave: "Synthwave",
  terminal: "Terminal",
};

export const THEME_DESCRIPTIONS: Record<Exclude<Theme, "system">, string> = {
  light: "Soft gray with pastel accents",
  dark: "Dark with subtle cool tones",
  midnight: "Extra dark for OLED",
  synthwave: "Neon 80s retro vibes",
  terminal: "Classic green phosphor CRT",
};

type ThemeProviderProps = {
  children: React.ReactNode;
  defaultTheme?: Theme;
  storageKey?: string;
};

/** A theme as the page shows it: `system` stands for the OS's light or dark. */
export type ResolvedTheme = Exclude<Theme, "system">;

type ThemeProviderState = {
  theme: Theme;
  resolvedTheme: ResolvedTheme;
  setTheme: (theme: Theme) => void;
  previewTheme: (theme: Theme) => void;
};

const initialState: ThemeProviderState = {
  theme: DEFAULT_THEME,
  resolvedTheme: DEFAULT_THEME,
  setTheme: () => null,
  previewTheme: () => null,
};

const ThemeProviderContext = createContext<ThemeProviderState>(initialState);

const SYSTEM_DARK_QUERY = "(prefers-color-scheme: dark)";

const systemTheme = (): ResolvedTheme =>
  window.matchMedia(SYSTEM_DARK_QUERY).matches ? "dark" : "light";

function ThemeProvider({
  children,
  defaultTheme = DEFAULT_THEME,
  storageKey = "vite-ui-theme",
  ...props
}: ThemeProviderProps) {
  const [theme, setTheme] = useState<Theme>(
    () => (localStorage.getItem(storageKey) as Theme) || defaultTheme,
  );
  // Read only while the theme is `system`, which is the only time it is watched.
  const [systemPrefers, setSystemPrefers] = useState<ResolvedTheme>(() =>
    theme === "system" ? systemTheme() : "dark",
  );
  const resolvedTheme = theme === "system" ? systemPrefers : theme;

  useEffect(() => {
    if (theme !== "system") return;
    const query = window.matchMedia(SYSTEM_DARK_QUERY);
    const follow = () => setSystemPrefers(systemTheme());
    follow();
    query.addEventListener("change", follow);
    return () => query.removeEventListener("change", follow);
  }, [theme]);

  useEffect(() => {
    const root = window.document.documentElement;

    // Set data-theme attribute for CSS [data-theme="..."] selectors
    root.setAttribute("data-theme", resolvedTheme);

    // Every theme but light is dark, so each also carries `.dark` for Tailwind's `dark:` variant.
    root.classList.remove(...themes);
    root.classList.add(resolvedTheme);
    if (resolvedTheme !== "light") root.classList.add("dark");
  }, [resolvedTheme]);

  const value = {
    theme,
    resolvedTheme,
    setTheme: (theme: Theme) => {
      localStorage.setItem(storageKey, theme);
      setTheme(theme);
    },
    previewTheme: (theme: Theme) => {
      // Set theme without saving to localStorage
      setTheme(theme);
    },
  };

  return (
    <ThemeProviderContext.Provider {...props} value={value}>
      {children}
    </ThemeProviderContext.Provider>
  );
}

const useTheme = () => {
  const context = useContext(ThemeProviderContext);

  if (context === undefined)
    throw new Error("useTheme must be used within a ThemeProvider");

  return context;
};

export { ThemeProvider, useTheme };
