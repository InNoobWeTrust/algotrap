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

export const publishParameters = Type.Object(
  {
    symbol: Type.String({ pattern: "\\S", maxLength: 64 }),
    market_type: Type.Enum(["spot", "margin", "futures", "unknown"], {
      type: "string",
    }),
    action: Type.Enum([...directionalAction.enum, "WAIT"], { type: "string" }),
    confidence: Type.Number({ minimum: 0, maximum: 100 }),
    summary: nonblank,
    current_price: Type.Optional(Type.Number()),
    display_timeframes: Type.Optional(
      Type.Array(canonicalTimeframe, {
        minItems: 1,
        maxItems: 4,
        description:
          "Ordered timeframes (1-4) to render as chart images and Market Snapshot table rows. Include every timeframe compared in your analysis (e.g. ['4h', '1d']).",
      }),
    ),
    trade_plans: Type.Array(Type.Union([directionalPlan, waitPlan]), {
      minItems: 1,
    }),
  },
  closed,
);

const recordedDecision = Type.Object(
  {
    counter: Type.Integer({ minimum: 1 }),
    recorded_at_utc: nonblank,
    arguments: publishParameters,
  },
  closed,
);

export type PublishArguments = Static<typeof publishParameters>;
export type RecordedDecision = Static<typeof recordedDecision>;

export interface DecisionHistory {
  readRecent(): Promise<RecordedDecision[]>;
  recordBatch(decisions: readonly RecordedDecision[]): Promise<void>;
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

function validatePlanIntegrity(args: PublishArguments): void {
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
