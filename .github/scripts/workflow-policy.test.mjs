import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";

const workflow = readFileSync(
  new URL("../workflows/ci-release.yml", import.meta.url),
  "utf8",
);

test("develop runs CI without creating releases", () => {
  assert.match(workflow, /pull_request:\s+branches: \[main, develop\]/);
  assert.match(workflow, /push:\s+branches: \[main, develop\]/);
  assert.equal(
    workflow.match(/github\.ref == 'refs\/heads\/main'/g)?.length,
    2,
  );
});
