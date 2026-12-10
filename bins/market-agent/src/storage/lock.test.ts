import { expect, test } from "bun:test";
import { mkdtemp, rm, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { withStateLock } from "./lock.ts";

test("serializes concurrent callers and releases lock on errors", async () => {
  const dir = await mkdtemp(join(tmpdir(), "ma-lock-"));
  try {
    const order: string[] = [];
    const first = withStateLock(
      dir,
      "scan",
      async () => {
        order.push("first:start");
        await Bun.sleep(40);
        order.push("first:end");
      },
      { pollMs: 10, waitMs: 1_000 },
    );
    await Bun.sleep(10);
    const second = withStateLock(
      dir,
      "dream",
      async () => {
        order.push("second:run");
      },
      { pollMs: 10, waitMs: 1_000 },
    );
    await Promise.all([first, second]);
    expect(order).toEqual(["first:start", "first:end", "second:run"]);

    await expect(
      withStateLock(dir, "failing", async () => {
        throw new Error("boom");
      }),
    ).rejects.toThrow("boom");

    const after = await withStateLock(dir, "ok", async () => "acquired");
    expect(after).toBe("acquired");
  } finally {
    await rm(dir, { recursive: true, force: true });
  }
});

test("reclaims stale lock files older than staleMs", async () => {
  const dir = await mkdtemp(join(tmpdir(), "ma-lock-stale-"));
  try {
    await writeFile(
      join(dir, ".state.lock"),
      JSON.stringify({
        pid: 999999,
        owner: "crashed",
        startedAt: new Date(Date.now() - 60_000).toISOString(),
      }),
      "utf8",
    );
    const result = await withStateLock(dir, "fresh", async () => "ok", {
      staleMs: 5_000,
      pollMs: 10,
      waitMs: 200,
    });
    expect(result).toBe("ok");
  } finally {
    await rm(dir, { recursive: true, force: true });
  }
});
