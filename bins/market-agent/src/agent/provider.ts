import { InMemoryCredentialStore } from "@earendil-works/pi-ai";
import {
  type CreateAgentSessionOptions,
  ModelRuntime,
} from "@earendil-works/pi-coding-agent";
import { type AppConfig, redactSecrets } from "../config.ts";

export type ProviderSessionOptions = Required<
  Pick<CreateAgentSessionOptions, "modelRuntime" | "model" | "thinkingLevel">
>;

const PROVIDER_ID = "market-agent";
const CHAT_API = "openai-completions";
const DEFAULT_MAX_TOKENS = 16_384;

export async function createConfiguredProvider(
  config: AppConfig,
): Promise<ProviderSessionOptions> {
  const maxTokens = Math.min(DEFAULT_MAX_TOKENS, config.llmContextWindow);
  const definition = {
    id: config.llmModel,
    name: config.llmModel,
    api: CHAT_API,
    input: ["text"] as ("text" | "image")[],
    reasoning: false,
    contextWindow: config.llmContextWindow,
    maxTokens,
    cost: { input: 0, output: 0, cacheRead: 0, cacheWrite: 0 },
    compat: {
      maxTokensField: "max_tokens" as const,
      supportsStore: false,
      supportsDeveloperRole: false,
      supportsUsageInStreaming: false,
      supportsReasoningEffort: false,
      promptCacheKeyMode: "disabled" as const,
      supportsLongCacheRetention: false,
      sendSessionAffinityHeaders: false,
    },
  };

  try {
    const runtime = await ModelRuntime.create({
      credentials: new InMemoryCredentialStore(),
      modelsPath: null,
      allowModelNetwork: false,
      refreshOnCreate: false,
    });
    runtime.registerProvider(PROVIDER_ID, {
      baseUrl: config.llmApiBase,
      api: CHAT_API,
      models: [definition],
    });
    await runtime.setRuntimeApiKey(PROVIDER_ID, config.llmApiKey);
    await runtime.refresh({ allowNetwork: false, providers: [PROVIDER_ID] });
    const model = runtime.getModel(PROVIDER_ID, config.llmModel);
    if (!model) {
      throw new Error(`Configured model '${config.llmModel}' unavailable`);
    }
    return { modelRuntime: runtime, model, thinkingLevel: "off" };
  } catch (err) {
    const msg = err instanceof Error ? err.message : String(err);
    throw new Error(
      `Provider setup failed: ${redactSecrets(msg, [config.llmApiKey])}`,
    );
  }
}
