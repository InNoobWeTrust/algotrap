import { describe, expect, test } from "bun:test";
import { loadConfig, redactSecrets } from "./config.ts";

function baseEnv(overrides: Record<string, string | undefined> = {}) {
  return {
    TICKERS:
      '[{"symbol":"BTC-USDT","sl_percent":0.02,"tol_percent":0.01,"default_tf":"4h"}]',
    LLM_API_BASE: "http://litellm:4000/v1/",
    LLM_API_KEY: "sk-secret-key-value",
    LLM_MODEL: "test-model",
    TELEGRAM_BOT_TOKEN: "123456:telegram-secret-token",
    TELEGRAM_CHAT_ID: "-100123456",
    ...overrides,
  };
}

describe("loadConfig", () => {
  test("defaults NOTIFY_WAIT to false, allows http/https LLM_API_BASE, and trims trailing slash", () => {
    const cfg = loadConfig(baseEnv(), "/app/market-agent");
    expect(cfg.notifyWait).toBe(false);
    expect(cfg.llmApiBase).toBe("http://litellm:4000/v1");
    expect(cfg.scanCron).toBe("1,31 * * * *");
    expect(cfg.scanTimezone).toBe("UTC");
    expect(cfg.scanHeadroomSecs).toBe(300);
    expect(cfg.dreamEnabled).toBe(true);
    expect(cfg.chartTfs).toEqual(["4h"]);
    expect(cfg.tickers[0]?.symbol).toBe("BTC-USDT");
  });

  test("parses explicit schedule overrides and allows zero SCAN_HEADROOM_SECS", () => {
    const cfg = loadConfig(
      baseEnv({
        NOTIFY_WAIT: "true",
        SCAN_CRON: "0 * * * *",
        SCAN_TIMEZONE: "Asia/Ho_Chi_Minh",
        SCAN_HEADROOM_SECS: "0",
        DREAM_ENABLED: "false",
      }),
    );
    expect(cfg.notifyWait).toBe(true);
    expect(cfg.scanCron).toBe("0 * * * *");
    expect(cfg.scanTimezone).toBe("Asia/Ho_Chi_Minh");
    expect(cfg.scanHeadroomSecs).toBe(0);
    expect(cfg.dreamEnabled).toBe(false);
  });

  test("rejects negative or non-integer SCAN_HEADROOM_SECS", () => {
    expect(() => loadConfig(baseEnv({ SCAN_HEADROOM_SECS: "-1" }))).toThrow(
      "SCAN_HEADROOM_SECS",
    );
    expect(() => loadConfig(baseEnv({ SCAN_HEADROOM_SECS: "12.5" }))).toThrow(
      "SCAN_HEADROOM_SECS",
    );
  });
});

describe("loadConfig security and dryRun", () => {
  test("redacts configured secrets from diagnostics", () => {
    const msg =
      "Error calling sk-secret-key-value and 123456:telegram-secret-token";
    expect(
      redactSecrets(msg, [
        "sk-secret-key-value",
        "123456:telegram-secret-token",
      ]),
    ).toBe("Error calling [REDACTED] and [REDACTED]");
  });

  test("allows missing Telegram credentials in dryRun mode while still requiring LLM and TICKERS", () => {
    const cfg = loadConfig(
      baseEnv({ TELEGRAM_BOT_TOKEN: undefined, TELEGRAM_CHAT_ID: undefined }),
      "/app/market-agent",
      { dryRun: true },
    );
    expect(cfg.telegramBotToken).toBe("");
    expect(cfg.telegramChatId).toBe("");
    expect(() =>
      loadConfig(
        baseEnv({
          TELEGRAM_BOT_TOKEN: undefined,
          TELEGRAM_CHAT_ID: undefined,
          LLM_API_KEY: undefined,
        }),
        "/app/market-agent",
        { dryRun: true },
      ),
    ).toThrow("LLM_API_KEY");
  });
});
