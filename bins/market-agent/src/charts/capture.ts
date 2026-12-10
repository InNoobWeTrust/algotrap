import {
  type AppConfig,
  extractUrlSecrets,
  redactSecrets,
  type TickerProfile,
} from "../config.ts";
import {
  normalizeCanonicalTimeframe,
  type RecordedDecision,
} from "../decisions/contracts.ts";

export interface ChartImage {
  timeframe: string;
  png: Uint8Array;
}

export interface TimeframeSnapshot {
  timeframe: string;
  open_utc: string;
  bars: number;
  close: number;
  ema200?: number | null;
  atr_percent?: number | null;
  rssi?: number | null;
  structure_power?: number | null;
  iching_summary?: string | null;
}

export interface RenderChartBundle {
  charts: Record<string, string>;
  snapshots: Record<string, TimeframeSnapshot>;
}

export interface DecisionVisuals {
  charts: ChartImage[];
  snapshots: TimeframeSnapshot[];
}

const BROWSERLESS_READY_FN = `() => {
  const el = document.querySelector('[data-chart-state]');
  if (!el) return false;
  if (el.dataset.chartState === 'failed') {
    throw new Error('Chart rendering failed');
  }
  return el.dataset.chartState === 'ready';
}`;

export function resolveDecisionTimeframes(
  decision: RecordedDecision,
  profile: TickerProfile | undefined,
  defaultChartTfs: readonly string[],
): string[] {
  const seen = new Set<string>();
  for (const rawTf of decision.arguments.display_timeframes ?? []) {
    const tf = normalizeCanonicalTimeframe(rawTf);
    if (tf) seen.add(tf);
  }
  for (const plan of decision.arguments.trade_plans) {
    const tf = normalizeCanonicalTimeframe(plan.timeframe);
    if (tf) seen.add(tf);
  }
  if (seen.size > 0) return [...seen];

  const fallback =
    normalizeCanonicalTimeframe(profile?.default_tf) ??
    normalizeCanonicalTimeframe(profile?.timeframes?.[0]) ??
    normalizeCanonicalTimeframe(defaultChartTfs[0]);
  return [fallback ?? "4h"];
}

export function buildBrowserlessScreenshotUrl(browserlessUrl: string): string {
  const url = new URL(browserlessUrl);
  const basePath = url.pathname.replace(/\/+$/, "");
  url.pathname = `${basePath}/screenshot`;
  return url.toString();
}

export async function renderChartsViaMcp(
  mcpBin: string,
  symbol: string,
  timeframes: readonly string[],
  profile?: TickerProfile,
): Promise<RenderChartBundle> {
  const payload: Record<string, unknown> = { symbol, timeframes };
  if (profile?.sl_percent !== undefined && profile?.tol_percent !== undefined) {
    payload.sl_percent = profile.sl_percent;
    payload.tol_percent = profile.tol_percent;
  }
  const proc = Bun.spawn([mcpBin, "render-chart", JSON.stringify(payload)], {
    stdout: "pipe",
    stderr: "pipe",
  });
  const [stdout, stderr, exitCode] = await Promise.all([
    new Response(proc.stdout).text(),
    new Response(proc.stderr).text(),
    proc.exited,
  ]);
  if (exitCode !== 0) {
    throw new Error(
      `algotrap-mcp render-chart exited ${exitCode}: ${stderr.trim()}`,
    );
  }
  const parsed = JSON.parse(stdout) as Partial<RenderChartBundle>;
  if (!parsed.charts || typeof parsed.charts !== "object") {
    throw new Error("algotrap-mcp render-chart returned invalid JSON payload");
  }
  return {
    charts: parsed.charts,
    snapshots:
      parsed.snapshots && typeof parsed.snapshots === "object"
        ? parsed.snapshots
        : {},
  };
}

export async function screenshotHtmlViaBrowserless(
  browserlessUrl: string,
  html: string,
  fetchFn: typeof fetch = fetch,
): Promise<Uint8Array> {
  const endpoint = buildBrowserlessScreenshotUrl(browserlessUrl);
  const resp = await fetchFn(endpoint, {
    method: "POST",
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify({
      html,
      options: { fullPage: false, type: "png" },
      viewport: { width: 1080, height: 1080 },
      waitForFunction: { fn: BROWSERLESS_READY_FN, timeout: 25_000 },
    }),
    signal: AbortSignal.timeout(30_000),
  });
  if (!resp.ok) {
    const body = await resp.text().catch(() => "");
    throw new Error(`Browserless HTTP ${resp.status}: ${body}`);
  }
  return new Uint8Array(await resp.arrayBuffer());
}

export async function captureDecisionCharts(
  config: AppConfig,
  decision: RecordedDecision,
  deps: {
    renderCharts?: typeof renderChartsViaMcp;
    screenshot?: typeof screenshotHtmlViaBrowserless;
  } = {},
): Promise<DecisionVisuals> {
  const symbol = decision.arguments.symbol;
  const profile = config.tickers.find(
    (t) => t.symbol.toLowerCase() === symbol.toLowerCase(),
  );
  const timeframes = resolveDecisionTimeframes(
    decision,
    profile,
    config.chartTfs,
  );
  const render = deps.renderCharts ?? renderChartsViaMcp;
  const capture = deps.screenshot ?? screenshotHtmlViaBrowserless;

  let bundle: RenderChartBundle;
  try {
    bundle = await render(config.mcpBin, symbol, timeframes, profile);
  } catch (err) {
    logCaptureError(symbol, timeframes, err, config.browserlessUrl);
    return { charts: [], snapshots: [] };
  }

  const snapshots = timeframes
    .map((tf) => bundle.snapshots[tf])
    .filter((s): s is TimeframeSnapshot => Boolean(s));
  const charts = await screenshotCharts(
    config.browserlessUrl,
    symbol,
    timeframes,
    bundle.charts,
    capture,
  );
  return { charts, snapshots };
}

async function screenshotCharts(
  browserlessUrl: string | undefined,
  symbol: string,
  timeframes: readonly string[],
  htmlByTf: Readonly<Record<string, string>>,
  capture: typeof screenshotHtmlViaBrowserless,
): Promise<ChartImage[]> {
  if (!browserlessUrl) return [];
  try {
    const images: ChartImage[] = [];
    for (const tf of timeframes) {
      const html = htmlByTf[tf];
      if (!html) continue;
      images.push({ timeframe: tf, png: await capture(browserlessUrl, html) });
    }
    return images;
  } catch (err) {
    logCaptureError(symbol, timeframes, err, browserlessUrl);
    return [];
  }
}

function logCaptureError(
  symbol: string,
  timeframes: readonly string[],
  err: unknown,
  browserlessUrl?: string,
): void {
  const msg = err instanceof Error ? err.message : String(err);
  const redacted = redactSecrets(msg, extractUrlSecrets(browserlessUrl));
  console.error(
    `Chart capture failed for ${symbol} (${timeframes.join(",")}): ${redacted}`,
  );
}
