<script setup lang="ts">
import { computed, useId } from "vue";

import { ENGLISH, type Labels } from "./labels";
import type { CheckResult, Report } from "./report";

// It shows the report as it is: the verdict and every number are computed by OmmaScore, never here.
const props = withDefaults(
  defineProps<{
    report: Report;
    /** The level of the component's heading in the host page; its subheading is one below. */
    headingLevel?: 1 | 2 | 3 | 4 | 5;
    labels?: Partial<Labels>;
  }>(),
  { headingLevel: 2, labels: () => ({}) },
);

const id = useId();
const text = computed<Labels>(() => ({ ...ENGLISH, ...props.labels }));
const accepted = computed(() => props.report.verdict === "accept");

// A rule's records are in `failed`, the outcome of every rule in `rules`.
const rules = computed(() =>
  props.report.rules.map((rule) => ({
    ...rule,
    records: props.report.failed.find((failed) => failed.rule === rule.rule)?.records ?? [],
  })),
);

function measure(record: CheckResult): string {
  const weight = record.weight ?? record.severity ?? text.value.unknown;
  return `${text.value.weight} ${weight}, ${text.value.confidence} ${record.confidence}`;
}
</script>

<template>
  <section class="omma-verdict" :aria-labelledby="id">
    <component :is="`h${headingLevel}`" :id="id" class="omma-verdict__title">
      {{ report.subject ?? text.noSubject }}
    </component>

    <p class="omma-verdict__decision" :data-verdict="report.verdict">
      <span aria-hidden="true">{{ accepted ? "✔" : "✖" }}</span>
      {{ accepted ? text.accept : text.reject }}
    </p>

    <dl class="omma-verdict__numbers">
      <dt>{{ text.health }}</dt>
      <dd data-field="health">
        {{ report.health ?? text.unknown }}
        <span v-if="report.cap">({{ text.capped(report.cap, report.health_uncapped) }})</span>
      </dd>
      <dt>{{ text.coverage }}</dt>
      <dd data-field="coverage">
        {{ report.coverage === null ? text.unknown : `${report.coverage} %` }}
        <span v-if="report.partial">({{ text.partial }})</span>
      </dd>
      <dt>{{ text.certainty }}</dt>
      <dd data-field="certainty">{{ report.certainty ?? text.unknown }}</dd>
      <dt>{{ text.suppressed }}</dt>
      <dd data-field="suppressed">
        {{
          report.suppressed_weight_share === undefined || report.suppressed_count === undefined
            ? text.unknown
            : `${report.suppressed_weight_share} % (${report.suppressed_count})`
        }}
      </dd>
      <dt>{{ text.policy }}</dt>
      <dd data-field="policy">
        {{ report.policy.name }}@{{ report.policy.version }}
        <span v-if="report.policy.looser_than_default">({{ text.looser }})</span>
      </dd>
      <dt>{{ text.today }}</dt>
      <dd data-field="today">{{ report.today }}</dd>
    </dl>

    <component :is="`h${headingLevel + 1}`" class="omma-verdict__subtitle">{{ text.rules }}</component>
    <ul class="omma-verdict__rules">
      <li v-for="rule in rules" :key="rule.rule" :data-rule="rule.rule" :data-ok="rule.ok">
        <span class="omma-verdict__sign" aria-hidden="true">{{ rule.ok ? "✔" : "✖" }}</span>
        <strong>{{ rule.ok ? text.holds : text.fails }}</strong>: <code>{{ rule.rule }}</code> — {{ rule.detail }}
        <details v-if="rule.records.length > 0">
          <summary>{{ text.records(rule.records.length) }}</summary>
          <ul>
            <li v-for="(record, index) in rule.records" :key="index">
              <code>{{ record.check }}</code> {{ record.outcome }}, {{ measure(record) }}
              <div v-if="record.part">{{ record.part.kind }} <code>{{ record.part.id }}</code></div>
              <div v-if="record.evidence">{{ record.evidence }}</div>
            </li>
          </ul>
        </details>
      </li>
    </ul>
  </section>
</template>

<style scoped>
/* No text or background colour: the host page's colours and theme apply, and the verdict is a word and a sign. */
.omma-verdict {
  overflow-wrap: anywhere;
}
.omma-verdict__decision {
  display: inline-block;
  border: 2px solid currentcolor;
  border-radius: 0.375rem;
  padding: 0.25rem 0.75rem;
  font-weight: 700;
}
.omma-verdict__decision[data-verdict="reject"] {
  border-style: dashed;
}
.omma-verdict__numbers {
  display: grid;
  grid-template-columns: max-content minmax(0, 1fr);
  gap: 0.25rem 1rem;
}
.omma-verdict__numbers dt {
  font-weight: 600;
}
.omma-verdict__numbers dd {
  margin: 0;
}
.omma-verdict__rules {
  padding-inline-start: 0;
  list-style: none;
}
.omma-verdict__rules > li {
  margin-block-end: 0.5rem;
}
.omma-verdict__sign {
  margin-inline-end: 0.375rem;
}
.omma-verdict summary {
  cursor: pointer;
  min-block-size: 1.5rem;
}
</style>
