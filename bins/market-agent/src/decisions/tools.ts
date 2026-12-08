import type { ToolDefinition } from "@earendil-works/pi-coding-agent";
import { Type } from "typebox";
import {
  type DecisionHistory,
  publishParameters,
  type RecordedDecision,
  validatePublishArguments,
  validateRecordedDecision,
} from "./contracts.ts";

const recentParameters = Type.Object({});

export function createDecisionTools(history: DecisionHistory) {
  const recorded: RecordedDecision[] = [];
  const state = { frozen: false };

  return {
    tools: [
      buildPublishTool(recorded, state) as unknown as ToolDefinition,
      buildRecentTool(history, recorded) as unknown as ToolDefinition,
    ],
    freeze() {
      state.frozen = true;
    },
    async commit(): Promise<RecordedDecision[]> {
      await history.recordBatch(recorded);
      return recorded.slice();
    },
  };
}

export function createReadOnlyDecisionTools(
  history: DecisionHistory,
): ToolDefinition[] {
  return [buildRecentTool(history, []) as unknown as ToolDefinition];
}

function buildPublishTool(
  recorded: RecordedDecision[],
  state: { frozen: boolean },
): ToolDefinition<typeof publishParameters, RecordedDecision> {
  return {
    name: "publish_analysis",
    label: "Record analysis",
    description:
      "Validate and record a decision (LONG, SHORT, or WAIT) into persistent history for post-exit Telegram publication.",
    parameters: publishParameters,
    prepareArguments: validatePublishArguments,
    executionMode: "sequential",
    async execute(_id, params, signal) {
      if (state.frozen) throw new Error("Invocation is already closed");
      signal?.throwIfAborted();
      const args = validatePublishArguments(params);
      const decision: RecordedDecision = {
        counter: recorded.length + 1,
        recorded_at_utc: new Date().toISOString(),
        notified: false,
        arguments: args,
      };
      validateRecordedDecision(decision);
      recorded.push(decision);
      return {
        content: [{ type: "text", text: JSON.stringify(decision) }],
        details: decision,
      };
    },
  };
}

function buildRecentTool(
  history: DecisionHistory,
  recorded: RecordedDecision[],
): ToolDefinition<typeof recentParameters, RecordedDecision[]> {
  return {
    name: "recent_decisions",
    label: "Recent decisions",
    description:
      "Read recent recorded decisions (LONG, SHORT, WAIT) with timestamps to evaluate prior calls against current measurements.",
    parameters: recentParameters,
    async execute() {
      const decisions = [...(await history.readRecent()), ...recorded];
      return {
        content: [{ type: "text", text: JSON.stringify(decisions) }],
        details: decisions,
      };
    },
  };
}
