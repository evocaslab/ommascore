# feat/explain-and-outputs

- `ommascore explain` and `verdict --format explain|markdown|sarif|badge`: why a verdict, a pull request summary, a SARIF
  2.1.0 log of the failures and a shields.io badge value (`ommascore_core::render`).
- Conformance kit: `conformance/run.py` runs any implementation, through an adapter, against the golden cases
  ([docs/conformance.md](../conformance.md)).
