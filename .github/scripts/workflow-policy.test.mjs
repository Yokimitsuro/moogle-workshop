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
  assert.doesNotMatch(job, /contents: write|TOKEN|gh release/);
});

test("only the last job publishes, with every file ready", () => {
  const publish = workflow.slice(workflow.indexOf("  publish:"));
  assert.match(publish, /needs: \[test, release\]/);
  assert.equal(workflow.split("contents: write").length - 1, 1);
  assert.match(publish, /contents: write/);
  assert.equal(workflow.split("gh release").length - 1, 1);
  assert.match(publish, /gh release create "v\$RELEASE_VERSION" release\/\* --target "\$GITHUB_SHA"/);
  assert.doesNotMatch(publish, /secrets\./);
});

test("the packages of Mac and Windows are checked before they are kept", () => {
  const release = workflow.slice(workflow.indexOf("  release:"), workflow.indexOf("  publish:"));
  for (const script of ["check-mac-app.sh", "check-windows-installer.ps1"]) {
    const check = release.indexOf(script);
    assert.ok(check > release.indexOf("- name: Build the packages"));
    assert.ok(check < release.indexOf("actions/upload-artifact"));
  }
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
