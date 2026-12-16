import { defineConfig } from "@playwright/test";

export default defineConfig({
  testDir: "./tests",
  // only one app at a time, they all use port 9222
  workers: 1,
  // app start can take up to 60s on ci, the test needs time after that
  timeout: 120_000,
  // list = live in the terminal, html = report with video + screenshot + trace
  // github = error shows up right on the actions run page
  reporter: process.env.CI ? [["list"], ["github"], ["html"]] : [["list"], ["html"]],
});
