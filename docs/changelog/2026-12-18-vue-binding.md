# feat/vue-binding

- New `bindings/vue/`: a Vue 3 component `VerdictReport` with typed props over `verdict-report/1` (health, coverage,
  verdict, rules and the records of each failed rule), WCAG 2.2 AA, tested on `golden/report/` with axe. Not published
  yet.
- New recipe `just q-vue` and the `vue-binding` commit hook run its lint, types and tests.
