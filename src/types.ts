// 与 Rust DTO 一一对应的类型定义（camelCase）。

export type SectorKind = "industry" | "concept" | "region";
export type DataStatus = "live" | "delayed" | "closed" | "stale" | "estimated";

export interface Meta {
  source: string;
  fetchTime: number;
  quoteTime: number | null;
  isValid: boolean;
  isDelayed: boolean;
  isEstimated: boolean;
  isClosedSnapshot: boolean;
  ageMs: number;
  status: DataStatus;
}

export interface SectorView {
  code: string;
  name: string;
  kind: string;
  pct: number;
  price: number;
  amount: number;
  up: number;
  down: number;
  flat: number;
  upRatio: number;
  leadName: string;
  leadCode: string;
  leadPct: number;
  mainInflow: number | null;
  limitUp: number;
  bigGain: number;
  coverage: "full" | "partial" | "none" | string;
  amountDelta5m: number;
  amountDeltaRatio: number;
  heat: number;
  heatRank: number;
  pctScore: number;
  pctRank: number;
  score: number;
  scoreRank: number;
  surge: number;
  surgeRank: number;
  delta5m: number;
  persistence: number;
  persistenceClass: string;
  rankSlope: number;
  meta: Meta;
}

export interface RankRow {
  rank: number;
  code: string;
  name: string;
  kind: string;
  pct: number;
  heat: number;
  score: number;
  amount: number;
  limitUp: number;
  bigGain: number;
  leadName: string;
  delta: number;
  surge: number;
}

export interface TopLists {
  industryHeat: RankRow[];
  conceptHeat: RankRow[];
  industryPct: RankRow[];
  conceptPct: RankRow[];
  amountSurge: RankRow[];
  surge5m: RankRow[];
}

export interface IndexQuote {
  code: string;
  name: string;
  price: number;
  pct: number;
  change: number;
  amount: number;
}

export interface MarketStats {
  up: number;
  down: number;
  flat: number;
  limitUp: number;
  limitDown: number;
  broken: number;
  touched: number;
  high5: number;
  high8: number;
  amount: number;
  scanned: number;
  total: number;
  coverage: number;
  scanAgeMs: number;
}

export interface MarketEvent {
  id: number;
  ts: number;
  day: string;
  minute: string;
  kind: string;
  level: string;
  objectCode: string;
  objectName: string;
  before: number;
  after: number;
  text: string;
  source: string;
}

export interface BumpRow {
  code: string;
  name: string;
  rank: number;
}

export interface BumpPoint {
  minute: string;
  rows: BumpRow[];
}

export interface SessionInfo {
  phase: string;
  label: string;
  isTrading: boolean;
  tradingDay: string;
  calendarVerified: boolean;
  note: string;
  serverTime: string;
}

export interface HealthItem {
  class: string;
  label: string;
  ok: boolean;
  consecutiveFailures: number;
  circuitOpen: boolean;
  lastLatencyMs: number;
  lastError: string | null;
  lastOkAt: number | null;
  requests: number;
  failures: number;
}

export interface Cockpit {
  market: MarketStats;
  indexes: IndexQuote[];
  lists: TopLists;
  persistence: SectorView[];
  bump: BumpPoint[];
  events: MarketEvent[];
  session: SessionInfo;
  health: HealthItem[];
  updatedAt: number;
  version: number;
  degraded: boolean;
  degradedReason: string | null;
}

export interface StockRow {
  code: string;
  name: string;
  price: number;
  pct: number;
  amount: number;
  limitRatio: number;
  limitPrice: number;
  isSt: boolean;
  industry: string;
  status: string;
  firstTime: string;
  lastTime: string;
  openCount: number;
  sealFund: number | null;
  consecutive: number;
  stat: string;
  turnoverRate: number | null;
  floatCap: number | null;
}

export interface Topics {
  sealed: StockRow[];
  broken: StockRow[];
  touched: StockRow[];
  sealedCount: number;
  brokenCount: number;
  touchedCount: number;
  limitDownCount: number;
  updatedAt: number;
}

export interface GroupRow {
  name: string;
  count: number;
  limitUp: number;
  pct: number;
}

export interface BigGain {
  rows: StockRow[];
  groups: GroupRow[];
  threshold: number;
  count: number;
  sealedCount: number;
  updatedAt: number;
}

export interface Surge {
  rows: SectorView[];
  series: MinutePoint[];
  updatedAt: number;
  windowMinutes: number;
}

export interface MinutePoint {
  minute: string;
  pct: number;
  amount: number;
  heat: number;
  pctScore: number;
  score: number;
  surge: number;
  up: number;
  down: number;
  limitUp: number;
  bigGain: number;
}

export interface SectorDetail {
  sector: SectorView;
  series: MinutePoint[];
  members: StockRow[];
  memberTotal: number;
  stats: {
    limitUp: number;
    bigGain: number;
    up: number;
    down: number;
    amount: number;
    top3AmountRatio: number;
    avgPct: number;
    medianPct: number;
  };
}

export interface MarketMinute {
  minute: string;
  up: number;
  down: number;
  flat: number;
  limitUp: number;
  limitDown: number;
  broken: number;
  high5: number;
  high8: number;
  amount: number;
}

export interface HistoryDayInfo {
  day: string;
  note: string;
  rows: number;
}

export interface HistoryDay {
  day: string;
  marketSeries: MarketMinute[];
  events: MarketEvent[];
  topSectors: SectorView[];
  limitUpCount: number;
}

export interface WatchItem {
  code: string;
  name: string;
  kind: string;
  group: string;
  sort: number;
  createdAt: number;
}

export interface NamingConfig {
  appTitle: string;
  tagline: string;
  cockpit: string;
  sectors: string;
  limitUp: string;
  bigGain: string;
  surge5m: string;
  history: string;
  settings: string;
}

export interface HeatWeights {
  limitUp: number;
  bigGain: number;
  amount: number;
  amountChange: number;
  upRatio: number;
  lead: number;
}
export interface PctWeights {
  pct: number;
  upRatio: number;
  median: number;
}
export interface ScoreWeights {
  p: number;
  h: number;
}
export interface SurgeWeights {
  amountDelta: number;
  pctDelta: number;
  upDelta: number;
  limitDelta: number;
  lead: number;
}
export interface PersistenceThresholds {
  strongScore: number;
  strongStd: number;
  risingScore: number;
  pulseScore: number;
  pulseSurge: number;
  fadeScore: number;
}
export interface MetricsConfig {
  heat: HeatWeights;
  pct: PctWeights;
  score: ScoreWeights;
  surge: SurgeWeights;
  persistence: PersistenceThresholds;
  bigGainThreshold: number;
}

export interface NetworkConfig {
  strategy: "turbo" | "standard" | "eco";
  sectorIntervalMs: number;
  poolIntervalMs: number;
  indexIntervalMs: number;
  sweepPagesPerTick: number;
  flowIntervalMs: number;
  maxConcurrency: number;
  conceptBatch: number;
  conceptIntervalMs: number;
  pollWhenClosed: boolean;
}

export interface AppConfig {
  version: number;
  ui: {
    theme: string;
    refreshMs: number;
    pageSize: number;
    showTreemap: boolean;
    showBump: boolean;
    reduceMotion: boolean;
  };
  network: NetworkConfig;
  metrics: MetricsConfig;
  storage: {
    retentionDays: number;
    dbPath: string | null;
    cleanupHour: number;
    cleanupMinute: number;
  };
  automation: { autostart: boolean; tray: boolean; startMinimized: boolean };
  naming: NamingConfig;
  datasource: {
    push2Host: string;
    push2exHost: string;
    push2hisHost: string;
    enableFallback: boolean;
  };
}

export interface Bootstrap {
  appVersion: string;
  settings: AppConfig;
  naming: NamingConfig;
  session: SessionInfo;
  health: HealthItem[];
  watchlist: WatchItem[];
  layout: string | null;
  dataDir: string;
  calendar: string[];
  calendarVerified: boolean;
  startedAt: number;
  degraded: boolean;
}

export type PageKey =
  | "cockpit"
  | "sectors"
  | "limit_up"
  | "big_gain"
  | "surge_5m"
  | "history"
  | "settings";
