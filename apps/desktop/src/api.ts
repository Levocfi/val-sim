import { invoke, isTauri } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import type {
  AgentCompendiumEntry,
  BattlePassPlan,
  BattlePassReport,
  BenchmarkResult,
  BootstrapState,
  CounterSwapRecommendation,
  FullCompOptimizationResult,
  MatchupAnalysisResult,
  MetaTournamentResult,
  Role,
  SyncProgress,
  TeamLoadoutOptimizationResult,
  TeamRoster,
  TelemetryBucketKey,
  WorkspaceState,
} from "./types";
import { loadStoredSnapshot, saveStoredSnapshot } from "./webStorage";

export function isTauriRuntime(): boolean {
  return isTauri();
}

type PendingCall = {
  resolve: (value: string) => void;
  reject: (reason: Error) => void;
};

let workerInstance: Worker | null = null;
let nextCallId = 1;
const pendingCalls = new Map<number, PendingCall>();
const webProgressListeners = new Set<(progress: SyncProgress) => void>();

function emitWebProgress(progress: SyncProgress) {
  for (const listener of webProgressListeners) {
    listener(progress);
  }
}

function getWorker(): Worker {
  if (!workerInstance) {
    workerInstance = new Worker(new URL("./worker/simWorker.ts", import.meta.url), {
      type: "module",
    });
    workerInstance.onmessage = (
      event: MessageEvent<{ id: number; ok: boolean; result?: string; error?: string }>,
    ) => {
      const { id, ok, result, error } = event.data;
      const pending = pendingCalls.get(id);
      if (!pending) return;
      pendingCalls.delete(id);
      if (ok && result !== undefined) {
        pending.resolve(result);
        return;
      }
      pending.reject(new Error(error ?? "WASM worker execution failed"));
    };
  }
  return workerInstance;
}

function callWorker(payload: Record<string, unknown>): Promise<string> {
  const worker = getWorker();
  const id = nextCallId++;
  return new Promise((resolve, reject) => {
    pendingCalls.set(id, { resolve, reject });
    worker.postMessage({ id, ...payload });
  });
}

async function persistWebSnapshot(): Promise<void> {
  try {
    const exported = await callWorker({ op: "export_snapshot_json" });
    await saveStoredSnapshot(exported);
  } catch {
    // Unsynced state has no dataset to persist yet.
  }
}

async function fetchHostedSnapshotJson(): Promise<string> {
  emitWebProgress({
    stage: "snapshot",
    completed: 1,
    total: 2,
    message: "Downloading pre-synced Valorant snapshot",
  });
  const res = await fetch("./snapshot.json", { cache: "no-store" });
  if (!res.ok) {
    throw new Error(
      `No hosted snapshot.json found (HTTP ${res.status}). Import an offline .json snapshot or run the GitHub Pages sync workflow.`,
    );
  }
  const text = await res.text();
  emitWebProgress({
    stage: "hydrate",
    completed: 2,
    total: 2,
    message: "Compiling lookup tables in Rust WebAssembly",
  });
  return text;
}

async function webBootstrap(): Promise<BootstrapState> {
  const cached = await loadStoredSnapshot();
  if (cached) {
    try {
      const json = await callWorker({ op: "import_snapshot_json", jsonText: cached });
      return JSON.parse(json) as BootstrapState;
    } catch {
      // Fall through to hosted snapshot if stored cache is invalid.
    }
  }

  try {
    const res = await fetch("./snapshot.json");
    if (res.ok) {
      const text = await res.text();
      const json = await callWorker({ op: "import_snapshot_json", jsonText: text });
      await saveStoredSnapshot(text);
      return JSON.parse(json) as BootstrapState;
    }
  } catch {
    // Unsynced static launch without hosted snapshot yet.
  }

  const json = await callWorker({ op: "get_bootstrap_state" });
  return JSON.parse(json) as BootstrapState;
}

export const api = {
  getBootstrapState: async (): Promise<BootstrapState> => {
    if (isTauri()) {
      return invoke<BootstrapState>("get_bootstrap_state");
    }
    return webBootstrap();
  },

  syncValorantData: async (): Promise<BootstrapState> => {
    if (isTauri()) {
      return invoke<BootstrapState>("sync_valorant_data");
    }
    const text = await fetchHostedSnapshotJson();
    const json = await callWorker({ op: "import_snapshot_json", jsonText: text });
    await saveStoredSnapshot(text);
    return JSON.parse(json) as BootstrapState;
  },

  onSyncProgress: (handler: (progress: SyncProgress) => void): Promise<UnlistenFn> => {
    if (isTauri()) {
      return listen<SyncProgress>("sync-progress", (event) => handler(event.payload));
    }
    webProgressListeners.add(handler);
    return Promise.resolve(() => {
      webProgressListeners.delete(handler);
    });
  },

  saveWorkspace: async (workspace: WorkspaceState): Promise<BootstrapState> => {
    if (isTauri()) {
      return invoke<BootstrapState>("save_workspace", { workspace });
    }
    const json = await callWorker({
      op: "save_workspace",
      workspaceJson: JSON.stringify(workspace),
    });
    await persistWebSnapshot();
    return JSON.parse(json) as BootstrapState;
  },

  analyzeMatchup: async (request: {
    team_a: TeamRoster;
    team_b: TeamRoster;
    map_id: string;
    bucket: TelemetryBucketKey;
    trials: number;
  }): Promise<MatchupAnalysisResult> => {
    if (isTauri()) {
      return invoke<MatchupAnalysisResult>("analyze_matchup_cmd", { request });
    }
    const json = await callWorker({
      op: "analyze_matchup",
      requestJson: JSON.stringify(request),
    });
    return JSON.parse(json) as MatchupAnalysisResult;
  },

  recommendSwaps: async (request: {
    team_a: TeamRoster;
    team_b: TeamRoster;
    map_id: string;
    bucket: TelemetryBucketKey;
    locked_slots: [boolean, boolean, boolean, boolean, boolean];
    banned_agents: string[];
    auto_ban_top_4: boolean;
    trials: number;
  }): Promise<CounterSwapRecommendation[]> => {
    if (isTauri()) {
      return invoke<CounterSwapRecommendation[]>("recommend_swaps_cmd", { request });
    }
    const json = await callWorker({
      op: "recommend_swaps",
      requestJson: JSON.stringify(request),
    });
    return JSON.parse(json) as CounterSwapRecommendation[];
  },

  optimizeComp: async (request: {
    team_a: TeamRoster;
    team_b: TeamRoster;
    map_id: string;
    bucket: TelemetryBucketKey;
    locked_slots: [boolean, boolean, boolean, boolean, boolean];
    banned_agents: string[];
    auto_ban_top_4: boolean;
    trials: number;
  }): Promise<FullCompOptimizationResult> => {
    if (isTauri()) {
      return invoke<FullCompOptimizationResult>("optimize_comp_cmd", { request });
    }
    const json = await callWorker({
      op: "optimize_comp",
      requestJson: JSON.stringify(request),
    });
    return JSON.parse(json) as FullCompOptimizationResult;
  },

  optimizeLoadouts: async (request: {
    team_a: TeamRoster;
    team_b: TeamRoster;
    map_id: string;
    bucket: TelemetryBucketKey;
    trials: number;
  }): Promise<TeamLoadoutOptimizationResult> => {
    if (isTauri()) {
      return invoke<TeamLoadoutOptimizationResult>("optimize_loadouts_cmd", { request });
    }
    const json = await callWorker({
      op: "optimize_loadouts",
      requestJson: JSON.stringify(request),
    });
    return JSON.parse(json) as TeamLoadoutOptimizationResult;
  },

  searchCompendium: async (filter: {
    role: Role | null;
    query: string;
  }): Promise<AgentCompendiumEntry[]> => {
    if (isTauri()) {
      return invoke<AgentCompendiumEntry[]>("search_compendium_cmd", { filter });
    }
    const json = await callWorker({
      op: "search_compendium",
      filterJson: JSON.stringify(filter),
    });
    return JSON.parse(json) as AgentCompendiumEntry[];
  },

  runTournament: async (
    forceRecompute: boolean,
    trialsPerPair = 6_000,
  ): Promise<MetaTournamentResult> => {
    if (isTauri()) {
      return invoke<MetaTournamentResult>("run_tournament_cmd", {
        forceRecompute,
        trialsPerPair,
      });
    }
    const json = await callWorker({
      op: "run_tournament",
      forceRecompute,
      trialsPerPair,
    });
    await persistWebSnapshot();
    return JSON.parse(json) as MetaTournamentResult;
  },

  runBenchmark: async (trials = 500_000): Promise<BenchmarkResult> => {
    if (isTauri()) {
      return invoke<BenchmarkResult>("run_benchmark_cmd", { trials });
    }
    const json = await callWorker({ op: "run_benchmark", trials });
    return JSON.parse(json) as BenchmarkResult;
  },

  exportSnapshotJson: async (): Promise<string> => {
    if (isTauri()) {
      return invoke<string>("export_snapshot_json");
    }
    return callWorker({ op: "export_snapshot_json" });
  },

  importSnapshotJson: async (jsonText: string): Promise<BootstrapState> => {
    if (isTauri()) {
      return invoke<BootstrapState>("import_snapshot_json", { jsonText });
    }
    const json = await callWorker({ op: "import_snapshot_json", jsonText });
    await saveStoredSnapshot(jsonText);
    return JSON.parse(json) as BootstrapState;
  },

  calculateBattlePass: async (plan: BattlePassPlan): Promise<BattlePassReport> => {
    if (isTauri()) {
      return invoke<BattlePassReport>("calculate_battle_pass_cmd", { plan });
    }
    const json = await callWorker({
      op: "calculate_battle_pass",
      planJson: JSON.stringify(plan),
    });
    return JSON.parse(json) as BattlePassReport;
  },
};
