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
    expect(cfg.scanIntervalSecs).toBe(900);
    expect(cfg.chartTfs).toEqual(["4h"]);
    expect(cfg.tickers[0]?.symbol).toBe("BTC-USDT");
  });

  test("enables NOTIFY_WAIT when explicitly true", () => {
    const cfg = loadConfig(
      baseEnv({ NOTIFY_WAIT: "true", SCAN_INTERVAL_SECS: "300" }),
    );
    expect(cfg.notifyWait).toBe(true);
    expect(cfg.scanIntervalSecs).toBe(300);
  });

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
