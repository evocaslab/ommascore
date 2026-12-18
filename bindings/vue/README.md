# @evocaslab/ommascore-vue

A Vue 3 component that shows one `verdict-report/1` (the output of `ommascore verdict --json`): the verdict, health,
coverage, the policy, every rule and the records behind each failed rule. It judges nothing; the report is already
judged. A number that is `null` is shown as "unknown", never as zero or as green.

Not published yet (`"private": true`; publishing is the maintainer's step). Until then, copy `src/` or link the folder.

```vue
<script setup lang="ts">
import { VerdictReport, type VerdictReportData } from "@evocaslab/ommascore-vue";

defineProps<{ report: VerdictReportData }>();
</script>

<template>
  <VerdictReport :report="report" :heading-level="2" />
</template>
```

## Props

| Prop | Type | Default | What |
| --- | --- | --- | --- |
| `report` | `VerdictReportData` | required | the report; its types follow `schema/verdict-report-1.schema.json` |
| `headingLevel` | `2` to `5` | `2` | the level of the component's heading; its sections take the next level |
| `labels` | `Partial<Labels>` | English | texts to translate or reword; what is left out stays English |

## Accessibility (WCAG 2.2 AA)

- Semantic HTML: one labelled `section`, a heading, a description list, lists and a real `table` with `scope` headers.
- Never colour alone: the verdict and each rule also say "Accepted" / "Rejected" and "holds" / "fails" in words.
- A wide records table scrolls inside a focusable region, so the page does not scroll sideways (1.4.10).
- The colours are `--ommascore-*` CSS variables; the defaults are at least 4.5:1 on their background (a test computes
  it) and the border 3:1. If you override them, keep those ratios.
- `eslint-plugin-vuejs-accessibility` (`flat/recommended`, as errors) lints the source, and the tests run axe with the
  WCAG 2.2 AA tags on every golden report case, with a canary that must fail. jsdom has no layout, so axe's colour
  contrast rule is off there; the ratio test above covers the default colours.

## Develop

```bash
just q-vue          # eslint, vue-tsc, vitest (also the `vue-binding` commit hook, so part of `just q-check`)
```

In `bindings/vue`: `pnpm install --frozen-lockfile`, then `pnpm run lint`, `pnpm run types`, `pnpm run test`.
Dependencies resolve with a 7-day release cooldown (`pnpm-workspace.yaml`) and install without package scripts.
