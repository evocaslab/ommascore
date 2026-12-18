<!--
SPDX-FileCopyrightText: 2026 EvoCASLab
SPDX-License-Identifier: MIT OR Apache-2.0
-->
<script setup lang="ts">
// Shows one `verdict-report/1`: the verdict, health, coverage, the rules and the records that failed them.
// No logic of the standard lives here: the report is already judged, the component only shows it.
// A number that is `null` is shown as "unknown", never as zero or green. Colour is never the only signal: the verdict,
// each rule and each outcome also say it in words.
import { computed, useId } from "vue";

import { defaultLabels } from "./labels";
import type { Labels, VerdictReportData } from "./types";

const props = withDefaults(
  defineProps<{
    report: VerdictReportData;
    /** The level of the component's own heading (2 to 5); the failed rules take the next one. */
    headingLevel?: 2 | 3 | 4 | 5;
    /** Texts to translate or reword; what is left out stays English. */
    labels?: Partial<Labels>;
  }>(),
  { headingLevel: 2, labels: () => ({}) },
);

const text = computed<Labels>(() => ({ ...defaultLabels, ...props.labels }));
const id = useId();
const heading = computed(() => `h${String(props.headingLevel)}`);
const subheading = computed(() => `h${String(Math.min(props.headingLevel + 1, 6))}`);
const accepted = computed(() => props.report.verdict === "accept");
const verdictText = computed(() => (accepted.value ? text.value.accept : text.value.reject));
const number = (value: number | null): string => (value === null ? text.value.unknown : String(value));
const percent = (value: number | null): string => (value === null ? text.value.unknown : `${String(value)} %`);
const weightOf = (record: { weight?: number; severity?: number }): string => number(record.weight ?? record.severity ?? null);
</script>

<template>
  <section
    class="ommascore-report"
    :class="accepted ? 'is-accept' : 'is-reject'"
    :aria-labelledby="`${id}-title`"
  >
    <component
      :is="heading"
      :id="`${id}-title`"
      class="ommascore-title"
    >
      <span
        class="ommascore-mark"
        aria-hidden="true"
      >{{ accepted ? "✓" : "✗" }}</span>
      {{ verdictText }}<template v-if="report.subject !== null">
        : {{ report.subject }}
      </template>
    </component>

    <dl class="ommascore-numbers">
      <div>
        <dt>{{ text.health }}</dt>
        <dd>
          <span data-testid="health">{{ number(report.health) }}</span>
          <meter
            v-if="report.health !== null"
            :aria-label="text.health"
            min="0"
            max="100"
            :value="report.health"
          />
        </dd>
      </div>
      <div>
        <dt>{{ text.coverage }}</dt>
        <dd>
          <span data-testid="coverage">{{ percent(report.coverage) }}</span>
          <meter
            v-if="report.coverage !== null"
            :aria-label="text.coverage"
            min="0"
            max="100"
            :value="Math.min(report.coverage, 100)"
          />
        </dd>
      </div>
      <div>
        <dt>{{ text.policy }}</dt>
        <dd data-testid="policy">
          {{ report.policy.name }}@{{ report.policy.version }}
        </dd>
      </div>
    </dl>

    <p
      v-if="report.partial"
      class="ommascore-note"
      data-testid="partial"
    >
      {{ text.partial }}
    </p>
    <p
      v-if="report.cap !== null"
      class="ommascore-note"
      data-testid="cap"
    >
      {{ text.capped(report.cap, report.health_uncapped) }}
    </p>

    <template v-if="report.rules.length > 0">
      <component
        :is="subheading"
        class="ommascore-subtitle"
      >
        {{ text.rules }}
      </component>
      <ul class="ommascore-rules">
        <li
          v-for="rule in report.rules"
          :key="rule.rule"
          :class="rule.ok ? 'is-ok' : 'is-bad'"
        >
          <span
            class="ommascore-mark"
            aria-hidden="true"
          >{{ rule.ok ? "✓" : "✗" }}</span>
          <strong>{{ rule.rule }}</strong>
          <span class="ommascore-state">{{ rule.ok ? text.rulesHold : text.rulesFail }}</span>
          <span class="ommascore-detail">{{ rule.detail }}</span>
        </li>
      </ul>
    </template>

    <template v-if="report.failed.length > 0">
      <component
        :is="subheading"
        class="ommascore-subtitle"
      >
        {{ text.failedRules }}
      </component>
      <div
        v-for="failed in report.failed"
        :key="failed.rule"
        class="ommascore-failed"
        data-testid="failed"
      >
        <p>
          <strong>{{ failed.rule }}</strong>: {{ failed.detail }}
        </p>
        <p
          v-if="failed.records.length === 0"
          class="ommascore-note"
        >
          {{ text.noRecords }}
        </p>
        <div
          v-else
          class="ommascore-scroll"
          role="region"
          :aria-label="`${text.records}: ${failed.rule}`"
          tabindex="0"
        >
          <table>
            <caption class="ommascore-hidden">
              {{ text.records }}: {{ failed.rule }}
            </caption>
            <thead>
              <tr>
                <th scope="col">
                  {{ text.recordColumns.subject }}
                </th>
                <th scope="col">
                  {{ text.recordColumns.check }}
                </th>
                <th scope="col">
                  {{ text.recordColumns.outcome }}
                </th>
                <th scope="col">
                  {{ text.recordColumns.weight }}
                </th>
                <th scope="col">
                  {{ text.recordColumns.confidence }}
                </th>
                <th scope="col">
                  {{ text.recordColumns.evidence }}
                </th>
              </tr>
            </thead>
            <tbody>
              <tr
                v-for="(record, index) in failed.records"
                :key="index"
              >
                <td>{{ record.subject }}</td>
                <td>{{ record.check }}</td>
                <td>{{ record.outcome }}</td>
                <td>{{ weightOf(record) }}</td>
                <td>{{ record.confidence }}</td>
                <td>{{ record.evidence ?? "" }}</td>
              </tr>
            </tbody>
          </table>
        </div>
      </div>
    </template>

    <template v-if="report.parts && report.parts.length > 0">
      <component
        :is="subheading"
        class="ommascore-subtitle"
      >
        {{ text.parts }}
      </component>
      <ul class="ommascore-parts">
        <li
          v-for="(part, index) in report.parts"
          :key="index"
        >
          <strong>{{ part.id ?? "-" }}</strong>
          {{ text.health }} {{ number(part.health) }}, {{ text.coverage }} {{ percent(part.coverage) }}
        </li>
      </ul>
    </template>
  </section>
</template>

<style scoped>
/* The look comes from --ommascore-* variables; the defaults pass 4.5:1 on their backgrounds. */
.ommascore-report {
  --ommascore-ok: #0b5d1e;
  --ommascore-bad: #9b1c1c;
  --ommascore-fg: #1a1a1a;
  --ommascore-muted: #4a4a4a;
  --ommascore-bg: #ffffff;
  --ommascore-line: #8a8a8a;
  color: var(--ommascore-fg);
  background: var(--ommascore-bg);
  border: 1px solid var(--ommascore-line);
  border-left-width: 6px;
  border-radius: 6px;
  padding: 1rem;
  font: inherit;
}
.ommascore-report.is-accept {
  border-left-color: var(--ommascore-ok);
}
.ommascore-report.is-reject {
  border-left-color: var(--ommascore-bad);
}
.is-accept .ommascore-title {
  color: var(--ommascore-ok);
}
.is-reject .ommascore-title {
  color: var(--ommascore-bad);
}
.ommascore-title,
.ommascore-subtitle {
  margin: 0 0 0.5rem;
}
.ommascore-subtitle {
  margin-top: 1rem;
  font-size: 1rem;
}
.ommascore-numbers {
  display: flex;
  flex-wrap: wrap;
  gap: 1rem 2rem;
  margin: 0;
}
.ommascore-numbers dt {
  color: var(--ommascore-muted);
}
.ommascore-numbers dd {
  margin: 0;
  font-size: 1.5rem;
  font-weight: 600;
}
.ommascore-numbers dd > span {
  display: block;
}
.ommascore-numbers meter {
  display: block;
  width: 8rem;
}
.ommascore-note {
  margin: 0.75rem 0 0;
}
.ommascore-rules,
.ommascore-parts {
  list-style: none;
  margin: 0;
  padding: 0;
}
.ommascore-rules li {
  display: flex;
  flex-wrap: wrap;
  gap: 0.25rem 0.5rem;
  padding: 0.25rem 0;
}
.ommascore-rules .is-ok .ommascore-mark {
  color: var(--ommascore-ok);
}
.ommascore-rules .is-bad .ommascore-mark {
  color: var(--ommascore-bad);
}
.ommascore-state,
.ommascore-detail {
  color: var(--ommascore-muted);
}
.ommascore-scroll {
  overflow-x: auto;
}
.ommascore-scroll:focus-visible {
  outline: 3px solid var(--ommascore-fg);
  outline-offset: 2px;
}
.ommascore-scroll table {
  border-collapse: collapse;
  min-width: 100%;
}
.ommascore-scroll th,
.ommascore-scroll td {
  border: 1px solid var(--ommascore-line);
  padding: 0.25rem 0.5rem;
  text-align: left;
}
.ommascore-hidden {
  position: absolute;
  width: 1px;
  height: 1px;
  overflow: hidden;
  clip-path: inset(50%);
  white-space: nowrap;
}
@media (forced-colors: active) {
  .ommascore-report {
    border-color: CanvasText;
  }
}
</style>
