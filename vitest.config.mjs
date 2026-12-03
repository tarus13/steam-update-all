import { defineConfig } from "vitest/config";

export default defineConfig({
  test: {
    include: ["tests/js/**/*.test.js"],
    environment: "node",
    coverage: {
      provider: "v8",
      include: ["button/**/*.js"],
      reporter: ["text", "lcov", "json-summary"],
      reportsDirectory: "reports/js-coverage",
    },
  },
});
