import test from "node:test";
import assert from "node:assert/strict";
import { build } from "esbuild";

process.env.TZ = "Asia/Ho_Chi_Minh";
const bundle = await build({
  entryPoints: ["desktop/src/productivity/model.ts"],
  bundle: true,
  write: false,
  format: "esm",
});
const { day, monday, plus, local, matches, move, progress } = await import(
  "data:text/javascript;base64," +
    Buffer.from(bundle.outputFiles[0].contents).toString("base64")
);
const now = new Date("2027-01-03T08:30:00+07:00");
const task = { status: "active", created_at: now.toISOString(), due_at: null };
test("Today uses local due dates at both midnight boundaries, independently of creation", () => {
  assert.equal(matches(task, "today", now), false);
  assert.equal(matches(task, "unscheduled", now), true);
  const due = (due_at) => ({
    ...task,
    created_at: "2025-01-01T00:00:00Z",
    due_at,
  });
  assert.equal(matches(due("2027-01-02T16:59:59Z"), "today", now), false);
  assert.equal(matches(due("2027-01-02T17:00:00Z"), "today", now), true);
  assert.equal(matches(due("2027-01-03T16:59:59Z"), "today", now), true);
  assert.equal(matches(due("2027-01-03T17:00:00Z"), "today", now), false);
  assert.equal(matches(due(now.toISOString()), "overdue", now), false);
  assert.equal(
    matches(due(new Date(+now - 1).toISOString()), "overdue", now),
    true,
  );
  assert.equal(
    matches(
      { ...due("2027-01-03T00:00:00Z"), status: "complete" },
      "overdue",
      now,
    ),
    false,
  );
});
test("Planner runs Monday to Sunday across year boundaries", () => {
  assert.equal(day(monday(now)), "2026-12-28");
  assert.equal(day(plus(monday(now), 7)), "2027-01-04");
  assert.equal(local(move(null, "2027-01-04")), "2027-01-04T17:00");
  assert.equal(
    local(move(now.toISOString(), "2027-01-04")),
    "2027-01-04T08:30",
  );
  assert.equal(move(now.toISOString(), ""), null);
});
test("Progress counts due items, streak and totals count completion days", () => {
  const completed = (n) => ({
    ...task,
    status: "complete",
    completed_at: plus(now, -n).toISOString(),
  });
  const list = [
    { ...completed(0), due_at: now.toISOString() },
    { ...task, due_at: now.toISOString() },
    completed(1),
    completed(2),
    completed(3),
    { ...completed(4), deleted_at: now.toISOString() },
  ];
  const stats = progress(list, now);
  assert.equal(stats.percent, 50);
  assert.equal(stats.streak, 4);
  assert.equal(stats.week, 4);
  assert.equal(stats.month, 3);
  assert.equal(progress([], now).percent, 0);
});
test("Trash is separate and recovery expires after exactly 30 days", () => {
  const deleted = { ...task, deleted_at: now.toISOString() };
  for (const v of ["week", "all", "unscheduled", "overview"])
    assert.equal(matches(deleted, v, now), false);
  assert.equal(matches(deleted, "trash", plus(now, 29)), true);
  assert.equal(matches(deleted, "trash", plus(now, 30)), false);
});
