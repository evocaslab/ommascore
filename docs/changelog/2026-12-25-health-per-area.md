# feat/health-per-area

Health per area next to the one total (B-261225-health-per-area-next-to-the-total).

- A policy file may name the area of a check or a checker (`[areas.checks]`, `[areas.checkers]`). The report, the text
  output, `explain` and the Markdown summary then list health and coverage per area and name the weakest; records
  without an area are counted as "no area given". The verdict and every number of the whole set are unchanged
  ([decision 0008](../decisions/0008-areas-in-policy.md)).
- The same in the Python binding and `docs/site/ommascore.js`; `golden/report/10` and `11` hold them equal.
- Public API of `ommascore-core`: `Policy` gains `areas`, `Report` gains `areas` and `weakest_area`.
