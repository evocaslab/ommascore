import vue from "@vitejs/plugin-vue";
import { defineConfig } from "vitest/config";

export default defineConfig({
  plugins: [vue()],
  test: {
    environment: "jsdom",
    // A test slower than this is marked with its time in the run output.
    slowTestThreshold: 300,
    include: ["tests/**/*.test.ts"],
  },
});
