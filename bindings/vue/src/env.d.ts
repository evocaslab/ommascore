// SPDX-FileCopyrightText: 2026 EvoCASLab
// SPDX-License-Identifier: MIT OR Apache-2.0

declare module "*.vue" {
  import type { DefineComponent } from "vue";
  const component: DefineComponent<object, object, unknown>;
  export default component;
}
