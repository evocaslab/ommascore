// SPDX-FileCopyrightText: 2026 EvoCASLab
// SPDX-License-Identifier: MIT OR Apache-2.0

import vue from "@vitejs/plugin-vue";
import { defineConfig } from "vitest/config";

export default defineConfig({
  plugins: [vue()],
  test: {
    environment: "jsdom",
    include: ["tests/**/*.test.ts"],
    // Slow tests are shown, never hidden (AGENTS.md "Slow tests").
    slowTestThreshold: 300,
  },
});
