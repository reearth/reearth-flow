import { defineConfig } from "i18next-cli";

export default defineConfig({
  locales: ["en", "ja", "es", "fr", "zh"],
  extract: {
    input: ["src/**/*.{ts,tsx}"],
    output: "src/lib/i18n/locales/{{language}}.json",
    // allow keys to be phrases having `:`, `.`
    nsSeparator: false,
    keySeparator: false,
    defaultValue: "",
    sort: false,
  },
});
