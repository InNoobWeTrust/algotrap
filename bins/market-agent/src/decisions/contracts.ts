import { type Static, Type } from "typebox";
import { Value } from "typebox/value";

export const CANONICAL_TIMEFRAMES = [
  "1m",
  "5m",
  "15m",
  "30m",
  "1h",
  "2h",
  "4h",
  "6h",
  "8h",
  "12h",
  "1d",
  "3d",
  "1w",
  "1M",
] as const;

const LOWERCASE_CANONICAL: ReadonlySet<string> = new Set(
  CANONICAL_TIMEFRAMES.filter((tf) => tf !== "1M" && tf !== "1m"),
);

export function normalizeCanonicalTimeframe(
  raw: string | null | undefined,
): string | undefined {
  const trimmed = raw?.trim();
  if (!trimmed) return undefined;
  if ((CANONICAL_TIMEFRAMES as readonly string[]).includes(trimmed)) {
    return trimmed;
  }
  const lower = trimmed.toLowerCase();
  return LOWERCASE_CANONICAL.has(lower) ? lower : undefined;
}

const nonblank = Type.String({ pattern: "\\S" });
const canonicalTimeframe = Type.Enum([...CANONICAL_TIMEFRAMES], {
  type: "string",
});
const directionalAction = Type.Enum(["LONG", "SHORT"], { type: "string" });
const closed = { additionalProperties: false };

const directionalPlan = Type.Object(
  {
    label: nonblank,
    rationale: nonblank,
    action: directionalAction,
    timeframe: canonicalTimeframe,
    entry: Type.Number(),
    target: Type.Number(),
    stop: Type.Number(),
    leverage: Type.Union([Type.Number({ exclusiveMinimum: 0 }), Type.Null()], {
      description: "Positive for margin/futures; null for spot/unknown.",
    }),
  },
  closed,
);

const waitPlan = Type.Object(
  {
    label: nonblank,
    rationale: nonblank,
    action: Type.Literal("WAIT"),
    timeframe: Type.Union([canonicalTimeframe, Type.Null()]),
    entry: Type.Null(),
    target: Type.Null(),
    stop: Type.Null(),
    leverage: Type.Null(),
  },
  closed,
);

const publishBaseFields = {
  symbol: Type.String({ pattern: "\\S", maxLength: 64 }),
  market_type: Type.Enum(["spot", "margin", "futures", "unknown"], {
    type: "string",
  }),
  action: Type.Enum([...directionalAction.enum, "WAIT"], { type: "string" }),
  confidence: Type.Number({ minimum: 0, maximum: 100 }),
  summary: Type.String({
    pattern: "\\S",
    description:
      "2-3 short, well-spaced paragraphs separated by a blank line (\\n\\n). Keep each sentence focused and avoid packing multiple raw numbers into one sentence.",
  }),
  current_price: Type.Optional(Type.Number()),
  display_timeframes: Type.Optional(
    Type.Array(canonicalTimeframe, {
      minItems: 1,
      maxItems: 4,
      description:
        "Ordered timeframes (1-4) to render as chart images and Market Snapshot cards. Include every timeframe compared in your analysis (e.g. ['4h', '1d']).",
    }),
  ),
  trade_plans: Type.Array(Type.Union([directionalPlan, waitPlan]), {
    minItems: 1,
  }),
};

const ichingReasoningSchema = Type.String({
  pattern: "\\S",
  description:
    "1-2 short plain-language paragraphs explaining what the active I-Ching hexagrams (Original, Mutual, Transformed), Ti/Yong element dynamics, and upcoming horizon transitions imply about crowd psychology, and how this cycle read actively shaped your decision, timing, or confidence.",
});

const shouldNotifySchema = Type.Boolean({
  description:
    "Set true ONLY for a genuinely new actionable signal, direction flip, or material thesis/level revision not already notified in recent_decisions. Set false if this repeats an already-notified call with nothing materially new.",
});

const notifyReasonSchema = Type.String({
  pattern: "\\S",
  description:
    "Brief 1-sentence reason why this call should be posted to Telegram or suppressed as a duplicate/unchanged thesis.",
});

export const publishParameters = Type.Object(
  {
    ...publishBaseFields,
    iching_reasoning: ichingReasoningSchema,
    should_notify: shouldNotifySchema,
    notify_reason: notifyReasonSchema,
  },
  closed,
);

const recordedArguments = Type.Object(
  {
    ...publishBaseFields,
    iching_reasoning: Type.Optional(nonblank),
    should_notify: Type.Optional(Type.Boolean()),
    notify_reason: Type.Optional(nonblank),
  },
  closed,
);

const recordedDecision = Type.Object(
  {
    counter: Type.Integer({ minimum: 1 }),
    recorded_at_utc: nonblank,
    notified: Type.Optional(Type.Boolean()),
    suppression_reason: Type.Optional(nonblank),
    arguments: recordedArguments,
  },
  closed,
);

export type PublishArguments = Static<typeof publishParameters>;
export type RecordedDecision = Static<typeof recordedDecision>;

export interface DeliveryUpdate {
  counter: number;
  recorded_at_utc: string;
  notified: boolean;
  suppression_reason?: string;
}

export interface DecisionHistory {
  readRecent(): Promise<RecordedDecision[]>;
  recordBatch(decisions: readonly RecordedDecision[]): Promise<void>;
  updateDelivery(updates: readonly DeliveryUpdate[]): Promise<void>;
}

export function validatePublishArguments(value: unknown): PublishArguments {
  if (!Value.Check(publishParameters, value)) {
    throw new TypeError("Publication requires complete decision arguments");
  }
  validatePlanIntegrity(value);
  return value;
}

export function validateRecordedDecision(
  value: unknown,
): asserts value is RecordedDecision {
  if (!Value.Check(recordedDecision, value)) {
    throw new TypeError("Invalid recorded decision shape");
  }
  validatePlanIntegrity(value.arguments);
}

function validatePlanIntegrity(
  args: Pick<PublishArguments, "current_price" | "market_type" | "trade_plans">,
): void {
  if (
    args.current_price !== undefined &&
    !Number.isFinite(args.current_price)
  ) {
    throw new TypeError("current_price must be finite when supplied");
  }
  const leveraged =
    args.market_type === "margin" || args.market_type === "futures";
  for (const plan of args.trade_plans) {
    if (plan.action !== "WAIT") {
      if (
        !Number.isFinite(plan.entry) ||
        !Number.isFinite(plan.target) ||
        !Number.isFinite(plan.stop)
      ) {
        throw new TypeError("Directional plan levels must be finite");
      }
      if (leveraged !== (plan.leverage !== null)) {
        throw new TypeError(
          "Directional plans require positive leverage for margin/futures and null otherwise",
        );
      }
    }
  }
}
