// Correctness and accessibility rules; types are checked by vue-tsc.
import vue from "eslint-plugin-vue";
import vueA11y from "eslint-plugin-vuejs-accessibility";
import tseslint from "typescript-eslint";

export default [
  { ignores: ["node_modules/**"] },
  ...tseslint.configs.recommended,
  ...vue.configs["flat/essential"],
  // Accessibility rules for templates (shared practice accessibility.md).
  ...vueA11y.configs["flat/recommended"],
  { files: ["**/*.vue"], languageOptions: { parserOptions: { parser: tseslint.parser } } },
];
