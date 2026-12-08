import { expect, test } from "bun:test";
import { mkdtemp, rm, utimes, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import {
  KB_TOPICS,
  listKbSummaries,
  readKbTopic,
  seedKb,
  writeKbTopic,
} from "./kb.ts";
import { pruneOldTranscripts } from "./retention.ts";

test("seeds 11 topics, supports append/replace, and blocks invalid topics or traversal", async () => {
  const dir = await mkdtemp(join(tmpdir(), "ma-kb-"));
  try {
    await seedKb(dir);
    const list = await listKbSummaries(dir);
    expect(list.map((e) => e.topic)).toEqual([...KB_TOPICS]);

    await writeKbTopic(
      dir,
      "lessons-learned",
      "Wait for 4h confirmation.",
      "append",
    );
    expect(await readKbTopic(dir, "lessons-learned")).toContain(
      "Wait for 4h confirmation.",
    );

    await writeKbTopic(
      dir,
      "lessons-learned",
      "# Consolidated\nOnly clean setups.",
      "replace",
    );
    expect(await readKbTopic(dir, "lessons-learned")).toBe(
      "# Consolidated\nOnly clean setups.",
    );

    await expect(writeKbTopic(dir, "unknown-topic", "nope")).rejects.toThrow(
      "Unknown KB topic",
    );
    await expect(
      writeKbTopic(dir, "lessons-learned", "read ../secret"),
    ).rejects.toThrow("path traversal");

    await writeKbTopic(dir, "lessons-learned", "x".repeat(8_000), "replace");
    expect((await readKbTopic(dir, "lessons-learned")).length).toBe(8_000);
    await expect(
      writeKbTopic(dir, "lessons-learned", "x".repeat(12_001), "replace"),
    ).rejects.toThrow("12000 character limit");
    await expect(
      writeKbTopic(dir, "lessons-learned", "x".repeat(4_001), "append"),
    ).rejects.toThrow("4000 character limit");
  } finally {
    await rm(dir, { recursive: true, force: true });
  }
});

test("rejects appends exceeding MAX_FILE_CHARS and leaves prior contents intact", async () => {
  const dir = await mkdtemp(join(tmpdir(), "ma-kb-cap-"));
  try {
    await writeKbTopic(dir, "risk-conditions", "a".repeat(3_500), "replace");
    for (let i = 0; i < 13; i += 1) {
      await writeKbTopic(dir, "risk-conditions", "b".repeat(3_500), "append");
    }
    const before = await readKbTopic(dir, "risk-conditions");
    await expect(
      writeKbTopic(dir, "risk-conditions", "c".repeat(3_500), "append"),
    ).rejects.toThrow("exceed 50000 chars");
    expect(await readKbTopic(dir, "risk-conditions")).toBe(before);
  } finally {
    await rm(dir, { recursive: true, force: true });
  }
});

test("prunes expired JSONL transcripts in pure JS when above soft threshold", async () => {
  const dir = await mkdtemp(join(tmpdir(), "ma-ret-"));
  try {
    const oldFile = join(dir, "old.jsonl");
    const freshFile = join(dir, "fresh.jsonl");
    await writeFile(oldFile, "x".repeat(200), "utf8");
    await writeFile(freshFile, "y".repeat(200), "utf8");
    const now = Date.now();
    const oldTime = new Date(now - 20 * 86_400_000);
    await utimes(oldFile, oldTime, oldTime);

    const res = await pruneOldTranscripts(dir, 14, 100, now);
    expect(res.deleted).toEqual([oldFile]);
    expect(res.remainingBytes).toBe(200);
  } finally {
    await rm(dir, { recursive: true, force: true });
  }
});
