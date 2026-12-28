import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";

const workflow = readFileSync(
  new URL("../workflows/ci-release.yml", import.meta.url),
  "utf8",
);
const desktopPackage = JSON.parse(
  readFileSync(new URL("../../apps/desktop/package.json", import.meta.url), "utf8"),
);

test("develop runs CI without creating releases", () => {
  assert.match(workflow, /pull_request:\s+branches: \[main, develop\]/);
  assert.match(workflow, /push:\s+branches: \[main, develop\]/);
  assert.equal(
    workflow.match(/github\.ref == 'refs\/heads\/main'/g)?.length,
    2,
  );
});

test("every CI job activates the frontend package manager version", () => {
  const expected = `corepack prepare ${desktopPackage.packageManager} --activate`;
  assert.equal(workflow.split(expected).length - 1, 3);
});

test("the Linux package to try is not published", () => {
  const job = workflow.slice(
    workflow.indexOf("  linux-package:"),
    workflow.indexOf("  release:"),
  );
  assert.match(job, /if: github\.event_name == 'push' && github\.ref == 'refs\/heads\/develop'/);
  assert.doesNotMatch(job, /contents: write|GITHUB_TOKEN|tauri-action/);
});

test("the frontend exists before Tauri compile-time checks", () => {
  const testJob = workflow.slice(
    workflow.indexOf("  test:"),
    workflow.indexOf("  linux-package:"),
  );
  assert.ok(
    testJob.indexOf("- name: Build frontend") <
      testJob.indexOf("- name: Lint Rust workspace"),
  );
});
