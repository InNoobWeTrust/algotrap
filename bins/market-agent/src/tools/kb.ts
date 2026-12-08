import type { ToolDefinition } from "@earendil-works/pi-coding-agent";
import { Type } from "typebox";
import {
  KB_TOPICS,
  listKbSummaries,
  readKbTopic,
  writeKbTopic,
} from "../storage/kb.ts";

const emptyParams = Type.Object({});
const topicEnum = Type.Enum([...KB_TOPICS], { type: "string" });
const readParams = Type.Object({ topic: topicEnum });
const writeParams = Type.Object({
  topic: topicEnum,
  content: Type.String({ minLength: 1 }),
  mode: Type.Optional(
    Type.Union([Type.Literal("append"), Type.Literal("replace")]),
  ),
});

export interface KbToolOptions {
  readOnly?: boolean;
}

export function createKbTools(
  stateDir: string,
  options: KbToolOptions = {},
): ToolDefinition[] {
  const listTool: ToolDefinition<typeof emptyParams, unknown> = {
    name: "list_kb",
    label: "List knowledge base",
    description: "List persistent KB topics and their current sizes.",
    parameters: emptyParams,
    async execute() {
      const topics = await listKbSummaries(stateDir);
      return {
        content: [{ type: "text", text: JSON.stringify(topics) }],
        details: topics,
      };
    },
  };

  const readTool: ToolDefinition<typeof readParams, string> = {
    name: "read_kb",
    label: "Read knowledge base topic",
    description: "Read a persistent markdown knowledge base topic.",
    parameters: readParams,
    async execute(_id, params) {
      const content = await readKbTopic(stateDir, params.topic);
      return { content: [{ type: "text", text: content }], details: content };
    },
  };

  const writeTool: ToolDefinition<typeof writeParams, string> = {
    name: "write_kb",
    label: "Write knowledge base topic",
    description:
      "Append to or consolidate a persistent KB topic to retain lessons across scans.",
    parameters: writeParams,
    async execute(_id, params) {
      const msg = await writeKbTopic(
        stateDir,
        params.topic,
        params.content,
        params.mode ?? "append",
      );
      return { content: [{ type: "text", text: msg }], details: msg };
    },
  };

  const tools = [
    listTool as unknown as ToolDefinition,
    readTool as unknown as ToolDefinition,
  ];
  if (!options.readOnly) {
    tools.push(writeTool as unknown as ToolDefinition);
  }
  return tools;
}
