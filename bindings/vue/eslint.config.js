// SPDX-FileCopyrightText: 2026 EvoCASLab
// SPDX-License-Identifier: MIT OR Apache-2.0

import js from "@eslint/js";
import vue from "eslint-plugin-vue";
import vueA11y from "eslint-plugin-vuejs-accessibility";
import tseslint from "typescript-eslint";
import vueParser from "vue-eslint-parser";

// Accessibility rules are errors (AGENTS.md: WCAG 2.2 AA, `flat/recommended` as errors).
const a11yErrors = Object.fromEntries(
  Object.entries(vueA11y.configs["flat/recommended"].at(-1)?.rules ?? {}).map(([name]) => [name, "error"]),
);

export default tseslint.config(
  { ignores: ["node_modules/"] },
  js.configs.recommended,
  ...tseslint.configs.strictTypeChecked,
  ...vue.configs["flat/recommended"],
  ...vueA11y.configs["flat/recommended"],
  {
    files: ["**/*.ts", "**/*.vue"],
    languageOptions: {
      parser: vueParser,
      parserOptions: {
        parser: tseslint.parser,
        projectService: { allowDefaultProject: ["eslint.config.js"] },
        extraFileExtensions: [".vue"],
        tsconfigRootDir: import.meta.dirname,
      },
    },
    rules: a11yErrors,
  },
  {
    files: ["eslint.config.js"],
    ...tseslint.configs.disableTypeChecked,
  },
);
