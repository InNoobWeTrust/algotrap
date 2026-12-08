import { randomUUID } from "node:crypto";
import { mkdir, readFile, rename, rm, writeFile } from "node:fs/promises";
import { join } from "node:path";

export const KB_TOPICS = [
  "market-regimes",
  "indicator-quirks",
  "ticker-personalities",
  "false-signal-patterns",
  "successful-setups",
  "weight-tuning-log",
  "risk-conditions",
  "cross-ticker-signals",
  "timeframe-biases",
  "iching-cycles",
  "lessons-learned",
] as const;

export type KbTopic = (typeof KB_TOPICS)[number];

const MAX_WRITE_CHARS = 4_000;
const MAX_REPLACE_CHARS = 12_000;
const MAX_FILE_CHARS = 50_000;

function isValidKbTopic(topic: string): topic is KbTopic {
  return (KB_TOPICS as readonly string[]).includes(topic);
}

function kbDir(stateDir: string): string {
  return join(stateDir, "kb");
}

function topicPath(stateDir: string, topic: KbTopic): string {
  return join(kbDir(stateDir), `${topic}.md`);
}

function humanizeTopic(topic: KbTopic): string {
  return topic
    .split("-")
    .map((word) => word.slice(0, 1).toUpperCase() + word.slice(1))
    .join(" ");
}

export async function seedKb(stateDir: string): Promise<void> {
  await mkdir(kbDir(stateDir), { recursive: true, mode: 0o700 });
  for (const topic of KB_TOPICS) {
    const file = topicPath(stateDir, topic);
    try {
      await readFile(file, "utf8");
    } catch {
      await writeFile(file, `# ${humanizeTopic(topic)}\n\n`, "utf8");
    }
  }
}

export async function listKbSummaries(
  stateDir: string,
): Promise<Array<{ topic: KbTopic; chars: number }>> {
  const summaries: Array<{ topic: KbTopic; chars: number }> = [];
  for (const topic of KB_TOPICS) {
    const content = await readKbTopic(stateDir, topic);
    summaries.push({ topic, chars: content.length });
  }
  return summaries;
}

export async function readKbTopic(
  stateDir: string,
  topic: string,
): Promise<string> {
  if (!isValidKbTopic(topic)) {
    throw new Error(
      `Unknown KB topic '${topic}'. Allowed: ${KB_TOPICS.join(", ")}`,
    );
  }
  try {
    return await readFile(topicPath(stateDir, topic), "utf8");
  } catch {
    return "";
  }
}

export async function writeKbTopic(
  stateDir: string,
  topic: string,
  content: string,
  mode: "append" | "replace" = "append",
): Promise<string> {
  if (!isValidKbTopic(topic)) {
    throw new Error(
      `Unknown KB topic '${topic}'. Allowed: ${KB_TOPICS.join(", ")}`,
    );
  }
  const limit = mode === "replace" ? MAX_REPLACE_CHARS : MAX_WRITE_CHARS;
  if (content.length > limit) {
    throw new Error(
      `Content exceeds ${limit} character limit (${content.length})`,
    );
  }
  if (content.includes("../") || content.includes("..\\")) {
    throw new Error("Content must not contain path traversal sequences");
  }
  await mkdir(kbDir(stateDir), { recursive: true, mode: 0o700 });
  const file = topicPath(stateDir, topic);
  const next =
    mode === "replace"
      ? content
      : `${(await readKbTopic(stateDir, topic)).trimEnd()}\n\n${content.trim()}\n`;
  if (next.length > MAX_FILE_CHARS) {
    throw new Error(
      `Topic '${topic}' would exceed ${MAX_FILE_CHARS} chars (${next.length}); consolidate with mode='replace'.`,
    );
  }
  const tmpFile = join(kbDir(stateDir), `.${randomUUID()}.${topic}.tmp`);
  try {
    await writeFile(tmpFile, next, "utf8");
    await rename(tmpFile, file);
  } catch (err) {
    await rm(tmpFile, { force: true }).catch(() => {});
    throw err;
  }
  return `Updated '${topic}' (${mode}, total ${next.length} chars).`;
}
