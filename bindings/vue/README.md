# OmmaScore for Vue

`OmmaVerdict` shows one `verdict-report/1`: the verdict, health, coverage, the suppressed share, policy, day and every rule, with the records
behind a failed one. It computes nothing: give it the JSON that `ommascore verdict --json` (or the Python binding)
wrote. It does not show the per-part table (`parts`).

It is not published to a registry yet (`"private": true` until the maintainer publishes it). The package ships its
`.vue` and `.ts` sources, so the app that uses it needs a Vue-aware bundler such as Vite. Vue 3.5 or newer.

```vue
<script setup lang="ts">
import { OmmaVerdict, type Report } from "@evocaslab/ommascore-vue";

defineProps<{ report: Report }>();
</script>

<template>
  <OmmaVerdict :report="report" />
</template>
```

| Prop | Type | Meaning |
| --- | --- | --- |
| `report` | `Report` | the `verdict-report/1` data; required |
| `headingLevel` | `1` to `5`, default `2` | the level of the subject heading in your page |
| `labels` | `Partial<Labels>` | replaces the built-in English strings (`ENGLISH`), for translation |

The component does not check the data at run time; validate input from outside against
[the schema](../../schema/verdict-report-1.schema.json).

Accessibility (WCAG 2.2 AA): the verdict is a word and a sign, never a colour alone; the component sets no text or
background colour, so your page's theme decides the contrast; the records open with the keyboard (`details`).

## Develop

In `bindings/vue/`:

```bash
pnpm install
```

```bash
pnpm run check
```

`check` runs ESLint (with the accessibility rules), `vue-tsc` and Vitest: the report cases of
[`golden/report/`](../../golden/report), an axe run with a canary, and the types against the schema. The repo's gate
(`just q-check`) runs it too.
