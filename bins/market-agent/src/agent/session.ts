import { mkdir } from "node:fs/promises";
import { join } from "node:path";
import {
  createAgentSession,
  createCodemodeExtension,
  createMcpExtension,
  DefaultResourceLoader,
  SessionManager,
  SettingsManager,
} from "@earendil-works/pi-coding-agent";
import { StdioTransport } from "@earendil-works/pi-mcp";
import {
  type AppConfig,
  redactSecrets,
  tickerProfilesJson,
} from "../config.ts";
import type {
  DeliveryUpdate,
  RecordedDecision,
} from "../decisions/contracts.ts";
import { createDecisionHistory } from "../decisions/history.ts";
import { createDecisionTools } from "../decisions/tools.ts";
import { seedKb } from "../storage/kb.ts";
import { pruneOldTranscripts } from "../storage/retention.ts";
import { createKbTools } from "../tools/kb.ts";
import { buildScanPrompt, buildSystemPrompt } from "./prompt.ts";
import { createConfiguredProvider } from "./provider.ts";

export interface SessionRunResult {
  decisions: RecordedDecision[];
  priorHistory: RecordedDecision[];
  sessionFile: string | undefined;
  updateDelivery: (updates: readonly DeliveryUpdate[]) => Promise<void>;
}

const ACTIVE_TOOLS = [
  "codemode",
  "publish_analysis",
  "recent_decisions",
  "list_kb",
  "read_kb",
  "write_kb",
  "mcp__market__*",
];

const MCP_ENV_ALLOWLIST = [
  "PATH",
  "HTTP_PROXY",
  "HTTPS_PROXY",
  "NO_PROXY",
  "http_proxy",
  "https_proxy",
  "no_proxy",
  "SSL_CERT_FILE",
  "SSL_CERT_DIR",
  "NODE_EXTRA_CA_CERTS",
] as const;

export async function runAnalysisSession(
  config: AppConfig,
): Promise<SessionRunResult> {
  const dirs = await prepareStateDirs(config);
  await seedKb(config.stateDir);
  await pruneOldTranscripts(dirs.sessionDir, config.retentionDays);

  const history = createDecisionHistory(
    join(config.stateDir, "history.json"),
    config.historyMaxEntries,
  );
  const priorHistory = await history.readRecent();
  const decisionTools = createDecisionTools(history);
  const kbTools = createKbTools(config.stateDir);
  const provider = await createConfiguredProvider(config);
  const { resourceLoader, settingsManager, closeTransports } =
    await createResources(dirs.workspace, dirs.agentDir, config);
  const manager = SessionManager.create(dirs.workspace, dirs.sessionDir);
  const { session, modelFallbackMessage, extensionsResult } =
    await createAgentSession({
      cwd: dirs.workspace,
      agentDir: dirs.agentDir,
      ...provider,
      resourceLoader,
      settingsManager,
      sessionManager: manager,
      customTools: [...decisionTools.tools, ...kbTools],
      tools: ACTIVE_TOOLS,
    });

  if (modelFallbackMessage || extensionsResult.errors.length > 0) {
    await closeTransports();
    session.dispose();
    throw new Error(
      `Pi session setup error: ${modelFallbackMessage ?? JSON.stringify(extensionsResult.errors)}`,
    );
  }

  const decisions = await executeSession(
    session,
    decisionTools,
    config,
    manager.getSessionFile(),
    closeTransports,
  );
  return {
    decisions,
    priorHistory,
    sessionFile: manager.getSessionFile(),
    updateDelivery: history.updateDelivery,
  };
}

async function executeSession(
  session: Awaited<ReturnType<typeof createAgentSession>>["session"],
  decisionTools: ReturnType<typeof createDecisionTools>,
  config: AppConfig,
  _sessionFile: string | undefined,
  closeTransports: () => Promise<void>,
): Promise<RecordedDecision[]> {
  const maxTurns = Math.max(16, 32 * config.tickers.length);
  let turns = 0;
  let abortReason: string | undefined;

  const unsubscribe = session.subscribe((event) => {
    if (event.type === "turn_end") {
      turns += 1;
      if (turns >= maxTurns && !abortReason) {
        abortReason = `Turn budget exceeded (${maxTurns})`;
        void session.abort();
      }
    }
  });
  const timer = setTimeout(() => {
    if (!abortReason) {
      abortReason = `Analysis timed out after ${config.timeoutMs}ms`;
      void session.abort();
    }
  }, config.timeoutMs);

  try {
    await session.bindExtensions({});
    await session.prompt(buildScanPrompt(config.tickers, config.chartTfs), {
      expandPromptTemplates: false,
    });
    await session.waitForIdle();
    verifySessionOutcome(session, abortReason, config);
    return await decisionTools.commit();
  } finally {
    decisionTools.freeze();
    clearTimeout(timer);
    unsubscribe();
    await shutdownSession(session, closeTransports);
  }
}

async function shutdownSession(
  session: Awaited<ReturnType<typeof createAgentSession>>["session"],
  closeTransports: () => Promise<void>,
): Promise<void> {
  try {
    if (session.extensionRunner.hasHandlers("session_shutdown")) {
      await session.extensionRunner.emit({
        type: "session_shutdown",
        reason: "quit",
      });
    }
  } catch {
    // Best-effort extension hook; transports are closed directly below.
  }
  await closeTransports();
  session.dispose();
}

function verifySessionOutcome(
  session: Awaited<ReturnType<typeof createAgentSession>>["session"],
  abortReason: string | undefined,
  config: AppConfig,
): void {
  if (abortReason) {
    throw new Error(abortReason);
  }
  const hasMcp = session
    .getCallableToolNames()
    .some((n) => n.startsWith("mcp__market__"));
  if (!hasMcp) {
    throw new Error("Market MCP tools did not register");
  }
  const last = session.messages.findLast((m) => m.role === "assistant");
  if (
    last?.role !== "assistant" ||
    last.stopReason === "error" ||
    last.stopReason === "aborted"
  ) {
    const detail =
      last?.role === "assistant" && last.errorMessage
        ? redactSecrets(last.errorMessage, [config.llmApiKey])
        : "assistant did not finish";
    throw new Error(`Analysis incomplete: ${detail}`);
  }
}

async function prepareStateDirs(config: AppConfig) {
  const sessionDir = join(config.stateDir, "sessions");
  const workspace = join(config.stateDir, "scratch");
  const agentDir = join(config.stateDir, "pi");
  await mkdir(sessionDir, { recursive: true, mode: 0o700 });
  await mkdir(workspace, { recursive: true, mode: 0o700 });
  await mkdir(agentDir, { recursive: true, mode: 0o700 });
  return { sessionDir, workspace, agentDir };
}

function buildMcpEnv(config: AppConfig): Record<string, string> {
  const env: Record<string, string> = {};
  for (const key of MCP_ENV_ALLOWLIST) {
    const value = process.env[key];
    if (value !== undefined) env[key] = value;
  }
  env.MARKET_AGENT_TICKER_PROFILES = tickerProfilesJson(
    config.tickers,
    config.chartTfs,
  );
  return env;
}

async function createResources(
  cwd: string,
  agentDir: string,
  config: AppConfig,
) {
  const settingsManager = SettingsManager.inMemory(
    { defaultTools: [] },
    { projectTrusted: false },
  );
  const mcpEnv = buildMcpEnv(config);
  const transports: StdioTransport[] = [];
  const mcpExtension = createMcpExtension({
    loadConfig: () => ({
      autoEnableCodemode: false,
      errors: [],
      servers: [
        {
          name: "market",
          source: "market-agent",
          scope: "extension",
          config: { command: config.mcpBin, exposure: "direct" },
        },
      ],
    }),
    createTransport: () => {
      const transport = new StdioTransport({
        command: config.mcpBin,
        cwd,
        env: mcpEnv,
        inheritEnv: false,
        stderr: "pipe",
      });
      transports.push(transport);
      return transport;
    },
    logPath: join(agentDir, "mcp.log"),
  });

  const resourceLoader = new DefaultResourceLoader({
    cwd,
    agentDir,
    settingsManager,
    noExtensions: true,
    noSkills: true,
    noPromptTemplates: true,
    noThemes: true,
    noContextFiles: true,
    extensionFactories: [
      createCodemodeExtension({ models: false }),
      mcpExtension,
    ],
    systemPrompt: "",
    appendSystemPrompt: [],
    systemPromptOverride: () => buildSystemPrompt(),
    appendSystemPromptOverride: () => [],
    agentsFilesOverride: () => ({ agentsFiles: [] }),
  });
  await resourceLoader.reload();
  return {
    resourceLoader,
    settingsManager,
    closeTransports: async () => {
      await Promise.allSettled(transports.map((t) => t.close()));
    },
  };
}
