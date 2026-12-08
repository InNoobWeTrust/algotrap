import { existsSync } from "node:fs";
import { homedir } from "node:os";
import { dirname, join, resolve } from "node:path";

export interface TickerProfile {
  symbol: string;
  sl_percent?: number;
  tol_percent?: number;
  default_tf?: string;
  timeframes?: string[];
}

export interface AppConfig {
  tickers: TickerProfile[];
  chartTfs: string[];
  llmApiBase: string;
  llmApiKey: string;
  llmModel: string;
  llmContextWindow: number;
  telegramBotToken: string;
  telegramChatId: string;
  browserlessUrl?: string;
  stateDir: string;
  mcpBin: string;
  scanCron: string;
  scanTimezone: string;
  scanHeadroomSecs: number;
  dreamEnabled: boolean;
  notifyWait: boolean;
  retentionDays: number;
  historyMaxEntries: number;
  timeoutMs: number;
}

export type EnvSource = Readonly<Record<string, string | undefined>>;

export interface LoadConfigOptions {
  dryRun?: boolean;
}

const SECRET_QUERY_KEY = /^(token|api[_-]?key|key|secret)$/i;

export function extractUrlSecrets(rawUrl?: string): string[] {
  if (!rawUrl?.trim()) return [];
  try {
    const parsed = new URL(rawUrl);
    const out: string[] = [];
    if (parsed.password) out.push(parsed.password);
    if (parsed.username) out.push(parsed.username);
    for (const [k, v] of parsed.searchParams.entries()) {
      if (SECRET_QUERY_KEY.test(k) && v) out.push(v);
    }
    return out;
  } catch {
    return [];
  }
}

export function redactSecrets(
  text: string,
  secrets: readonly (string | undefined)[],
): string {
  let out = text;
  for (const secret of secrets) {
    if (secret && secret.length >= 4) {
      out = out.split(secret).join("[REDACTED]");
    }
  }
  return out;
}

export function tickerProfilesJson(
  tickers: readonly TickerProfile[],
  defaultChartTfs: readonly string[],
): string {
  const entries = tickers
    .filter((t) => t.sl_percent !== undefined && t.tol_percent !== undefined)
    .map((t) => ({
      symbol: t.symbol,
      timeframes: t.timeframes?.length ? t.timeframes : defaultChartTfs,
      sl_percent: t.sl_percent,
      tol_percent: t.tol_percent,
    }));
  return JSON.stringify(entries);
}

export function loadConfig(
  env: EnvSource = process.env,
  execPath: string = process.execPath,
  options: LoadConfigOptions = {},
): AppConfig {
  return {
    tickers: parseTickers(requireNonBlank(env, "TICKERS")),
    chartTfs: parseCsv(env.CHART_TFS, ["4h"]),
    llmApiBase: parseApiBase(requireNonBlank(env, "LLM_API_BASE")),
    llmApiKey: requireNonBlank(env, "LLM_API_KEY"),
    llmModel: requireNonBlank(env, "LLM_MODEL"),
    llmContextWindow: parsePosInt(
      env.LLM_CONTEXT_WINDOW,
      128_000,
      "LLM_CONTEXT_WINDOW",
    ),
    telegramBotToken: resolveTelegramSetting(
      env,
      "TELEGRAM_BOT_TOKEN",
      options.dryRun,
    ),
    telegramChatId: resolveTelegramSetting(
      env,
      "TELEGRAM_CHAT_ID",
      options.dryRun,
    ),
    browserlessUrl: env.BROWSERLESS_URL?.trim() || undefined,
    stateDir: resolveStateDir(env),
    mcpBin: resolveMcpBin(env, execPath),
    ...loadScheduleConfig(env),
    notifyWait: parseBool(env.NOTIFY_WAIT, false),
    retentionDays: parsePosInt(
      env.MARKET_AGENT_RETENTION_DAYS,
      14,
      "MARKET_AGENT_RETENTION_DAYS",
    ),
    historyMaxEntries: parsePosInt(
      env.MARKET_AGENT_HISTORY_MAX_ENTRIES,
      100,
      "MARKET_AGENT_HISTORY_MAX_ENTRIES",
    ),
    timeoutMs: parsePosInt(
      env.MARKET_AGENT_TIMEOUT_MS,
      600_000,
      "MARKET_AGENT_TIMEOUT_MS",
    ),
  };
}

function loadScheduleConfig(env: EnvSource) {
  return {
    scanCron: env.SCAN_CRON?.trim() || "1,31 * * * *",
    scanTimezone: env.SCAN_TIMEZONE?.trim() || "UTC",
    scanHeadroomSecs: parseIntWithMin(
      env.SCAN_HEADROOM_SECS,
      300,
      "SCAN_HEADROOM_SECS",
      0,
    ),
    dreamEnabled: parseBool(env.DREAM_ENABLED, true),
  };
}

function resolveTelegramSetting(
  env: EnvSource,
  key: string,
  dryRun?: boolean,
): string {
  return dryRun ? (env[key]?.trim() ?? "") : requireNonBlank(env, key);
}

function requireNonBlank(env: EnvSource, key: string): string {
  const value = env[key]?.trim();
  if (!value) throw new Error(`${key} is required and must be non-empty`);
  return value;
}

function parseTickers(raw: string): TickerProfile[] {
  let parsed: unknown;
  try {
    parsed = JSON.parse(raw);
  } catch {
    throw new Error("TICKERS must be a valid JSON array");
  }
  if (!Array.isArray(parsed) || parsed.length === 0) {
    throw new Error("TICKERS must be a non-empty JSON array");
  }
  return parsed.map((entry) => parseTickerEntry(entry));
}

function parseTickerEntry(entry: unknown): TickerProfile {
  if (typeof entry === "string" && entry.trim().length > 0) {
    return { symbol: entry.trim() };
  }
  if (!entry || typeof entry !== "object") {
    throw new Error("Each TICKERS entry must be a non-empty string or object");
  }
  const rec = entry as Record<string, unknown>;
  const symbol = typeof rec.symbol === "string" ? rec.symbol.trim() : "";
  if (!symbol) {
    throw new Error("Each TICKERS object must include a non-empty symbol");
  }
  return {
    symbol,
    sl_percent: optionalFiniteNumber(rec.sl_percent),
    tol_percent: optionalFiniteNumber(rec.tol_percent),
    default_tf: optionalNonBlank(rec.default_tf),
    timeframes: optionalStringArray(rec.timeframes),
  };
}

function optionalFiniteNumber(val: unknown): number | undefined {
  return typeof val === "number" && Number.isFinite(val) ? val : undefined;
}

function optionalNonBlank(val: unknown): string | undefined {
  return typeof val === "string" && val.trim().length > 0
    ? val.trim()
    : undefined;
}

function optionalStringArray(val: unknown): string[] | undefined {
  if (!Array.isArray(val)) return undefined;
  return val.filter((v): v is string => typeof v === "string");
}

function parseCsv(raw: string | undefined, fallback: string[]): string[] {
  if (!raw?.trim()) return fallback;
  const items = raw
    .split(",")
    .map((s) => s.trim())
    .filter(Boolean);
  return items.length > 0 ? items : fallback;
}

function parseApiBase(raw: string): string {
  let parsed: URL;
  try {
    parsed = new URL(raw);
  } catch {
    throw new Error("LLM_API_BASE must be a valid URL");
  }
  if (parsed.protocol !== "https:" && parsed.protocol !== "http:") {
    throw new Error("LLM_API_BASE must use http or https");
  }
  if (parsed.username || parsed.password) {
    throw new Error("LLM_API_BASE must not embed credentials");
  }
  if (/\/chat\/completions\/?$/i.test(parsed.pathname)) {
    throw new Error("LLM_API_BASE must not end with /chat/completions");
  }
  return raw.replace(/\/+$/, "");
}

function resolveStateDir(env: EnvSource): string {
  if (env.STATE_DIR?.trim()) return resolve(env.STATE_DIR.trim());
  const xdg = env.XDG_STATE_HOME?.trim() || join(homedir(), ".local", "state");
  return resolve(join(xdg, "market-agent"));
}

function resolveMcpBin(env: EnvSource, execPath: string): string {
  if (env.MARKET_AGENT_MCP_BIN?.trim()) {
    return resolve(env.MARKET_AGENT_MCP_BIN.trim());
  }
  const sibling = join(dirname(execPath), "algotrap-mcp");
  if (existsSync(sibling)) return sibling;
  return "algotrap-mcp";
}

function parsePosInt(
  raw: string | undefined,
  fallback: number,
  name: string,
): number {
  return parseIntWithMin(raw, fallback, name, 1);
}

function parseIntWithMin(
  raw: string | undefined,
  fallback: number,
  name: string,
  min: number,
): number {
  if (!raw?.trim()) return fallback;
  const n = Number(raw);
  if (!Number.isSafeInteger(n) || n < min) {
    const label = min === 0 ? "non-negative" : "positive";
    throw new Error(`${name} must be a ${label} integer`);
  }
  return n;
}

function parseBool(raw: string | undefined, fallback: boolean): boolean {
  if (!raw?.trim()) return fallback;
  const normalized = raw.trim().toLowerCase();
  if (normalized === "true" || normalized === "1" || normalized === "yes")
    return true;
  if (normalized === "false" || normalized === "0" || normalized === "no")
    return false;
  throw new Error(`Invalid boolean value: ${raw}`);
}
