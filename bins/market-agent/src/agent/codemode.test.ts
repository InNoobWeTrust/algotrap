import { describe, expect, test } from "bun:test";
import {
  createCodemodeExtension,
  SessionManager,
  type ToolDefinition,
} from "@earendil-works/pi-coding-agent";

describe("Pi SDK codemode QuickJS-WASI runtime", () => {
  test("registers via createCodemodeExtension and executes JavaScript under Bun", async () => {
    let registered: ToolDefinition | undefined;
    const ext = createCodemodeExtension({ models: false });
    ext({
      registerTool(tool: ToolDefinition) {
        registered = tool;
      },
      getSettings: () => ({}),
      getAllTools: () => [],
      appendEntry: () => {},
    } as never);

    expect(registered?.name).toBe("codemode");
    const result = await registered?.execute(
      "cm-1",
      {
        code: "const sum = [1, 2, 3].reduce((a, b) => a + b, 0); return { sum };",
      },
      undefined,
      undefined,
      {
        hasUI: false,
        tools: [],
        sessionManager: SessionManager.inMemory(),
      } as never,
    );
    const text = (result?.content ?? [])
      .filter((c): c is { type: "text"; text: string } => c.type === "text")
      .map((c) => c.text)
      .join("\n");
    expect(text).toContain("Script completed");
    expect(text).toContain("6");
  });
});
