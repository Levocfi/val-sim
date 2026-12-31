import { useEffect, useRef, useState } from "react";
import { Button, ProgressBar, Theme } from "@astryxdesign/core";
import { neutralTheme } from "@astryxdesign/theme-neutral";
import { api, isTauriRuntime } from "./api";
import { BalanceTab } from "./components/BalanceTab";
import { BattlePassTab } from "./components/BattlePassTab";
import { LoadoutsTab } from "./components/LoadoutsTab";
import { MatchupTab } from "./components/MatchupTab";
import { RosterPanel } from "./components/RosterPanel";
import { SwapsTab } from "./components/SwapsTab";
import { TournamentTab } from "./components/TournamentTab";
import type {
  AgentLoadoutSelection,
  BenchmarkResult,
  BootstrapState,
  CounterSwapRecommendation,
  FullCompOptimizationResult,
  MatchupAnalysisResult,
  MetaComp,
  MetaTournamentResult,
  Queue,
  RankTier,
  Region,
  SyncProgress,
  TeamLoadoutOptimizationResult,
  TeamRoster,
  WorkspaceState,
} from "./types";
import {
  ALL_REGIONS,
  ALL_TIERS,
  DEFAULT_BATTLE_PASS_PLAN,
  defaultMetaLoadout,
  fmtPct,
} from "./types";

type ActiveTab = "matchup" | "swaps" | "loadouts" | "tournament" | "balance" | "battlepass";

export function App() {
  const [bootstrap, setBootstrap] = useState<BootstrapState | null>(null);
  const [tab, setTab] = useState<ActiveTab>("matchup");
  const [error, setError] = useState<string | null>(null);

  const [syncing, setSyncing] = useState(false);
  const [syncProgress, setSyncProgress] = useState<SyncProgress | null>(null);

  const [analysis, setAnalysis] = useState<MatchupAnalysisResult | null>(null);
  const [loadingAnalysis, setLoadingAnalysis] = useState(false);

  const [swaps, setSwaps] = useState<CounterSwapRecommendation[]>([]);
  const [loadingSwaps, setLoadingSwaps] = useState(false);
  const [compOpt, setCompOpt] = useState<FullCompOptimizationResult | null>(null);
  const [loadingComp, setLoadingComp] = useState(false);

  const [loadoutOpt, setLoadoutOpt] = useState<TeamLoadoutOptimizationResult | null>(null);
  const [loadingLoadouts, setLoadingLoadouts] = useState(false);

  const [tournament, setTournament] = useState<MetaTournamentResult | null>(null);
  const [loadingTournament, setLoadingTournament] = useState(false);

  const [benchmark, setBenchmark] = useState<BenchmarkResult | null>(null);
  const [loadingBench, setLoadingBench] = useState(false);

  const fileInputRef = useRef<HTMLInputElement | null>(null);

  useEffect(() => {
    api
      .getBootstrapState()
      .then((state) => setBootstrap(state))
      .catch((err) => setError(String(err)));

    const unlistenPromise = api.onSyncProgress((progress) => setSyncProgress(progress));
    return () => {
      unlistenPromise.then((fn) => fn()).catch(() => {});
    };
  }, []);

  const workspace = bootstrap?.workspace ?? null;
  const dataset = bootstrap?.dataset ?? null;
  const mode = workspace?.theme === "light" ? "light" : "dark";
  const isNative = isTauriRuntime();

  const persistWorkspace = async (next: WorkspaceState) => {
    setError(null);
    try {
      const updated = await api.saveWorkspace(next);
      setBootstrap(updated);
    } catch (err) {
      setError(String(err));
    }
  };

  const handleLiveSync = async () => {
    setSyncing(true);
    setError(null);
    setSyncProgress({
      stage: "init",
      completed: 0,
      total: 1,
      message: isNative ? "Connecting to valorant-api.com" : "Fetching hosted snapshot.json",
    });
    try {
      const updated = await api.syncValorantData();
      setBootstrap(updated);
      setAnalysis(null);
      setSwaps([]);
      setCompOpt(null);
      setLoadoutOpt(null);
      setTournament(null);
    } catch (err) {
      setError(String(err));
    } finally {
      setSyncing(false);
    }
  };

  const activeBucket = (ws: WorkspaceState) => ({
    queue: ws.queue,
    region: ws.region,
    tier: ws.queue === "Unrated" ? ("All" as RankTier) : ws.tier,
  });

  const handleAnalyze = async (wsOverride?: WorkspaceState) => {
    const ws = wsOverride ?? workspace;
    if (!ws || !bootstrap?.synced) return;
    setLoadingAnalysis(true);
    setError(null);
    try {
      const res = await api.analyzeMatchup({
        team_a: ws.team_a,
        team_b: ws.team_b,
        map_id: ws.map_id,
        bucket: activeBucket(ws),
        trials: ws.trials,
      });
      setAnalysis(res);
    } catch (err) {
      setError(String(err));
    } finally {
      setLoadingAnalysis(false);
    }
  };

  const handleRecommendSwaps = async () => {
    if (!workspace || !bootstrap?.synced) return;
    setLoadingSwaps(true);
    setError(null);
    try {
      const res = await api.recommendSwaps({
        team_a: workspace.team_a,
        team_b: workspace.team_b,
        map_id: workspace.map_id,
        bucket: activeBucket(workspace),
        locked_slots: workspace.locked_slots,
        banned_agents: workspace.banned_agents,
        auto_ban_top_4: workspace.auto_ban_top_4,
        trials: Math.min(workspace.trials, 30_000),
      });
      setSwaps(res);
    } catch (err) {
      setError(String(err));
    } finally {
      setLoadingSwaps(false);
    }
  };

  const handleOptimizeComp = async () => {
    if (!workspace || !bootstrap?.synced) return;
    setLoadingComp(true);
    setError(null);
    try {
      const res = await api.optimizeComp({
        team_a: workspace.team_a,
        team_b: workspace.team_b,
        map_id: workspace.map_id,
        bucket: activeBucket(workspace),
        locked_slots: workspace.locked_slots,
        banned_agents: workspace.banned_agents,
        auto_ban_top_4: workspace.auto_ban_top_4,
        trials: Math.min(workspace.trials, 35_000),
      });
      setCompOpt(res);
    } catch (err) {
      setError(String(err));
    } finally {
      setLoadingComp(false);
    }
  };

  const handleOptimizeLoadouts = async () => {
    if (!workspace || !bootstrap?.synced) return;
    setLoadingLoadouts(true);
    setError(null);
    try {
      const res = await api.optimizeLoadouts({
        team_a: workspace.team_a,
        team_b: workspace.team_b,
        map_id: workspace.map_id,
        bucket: activeBucket(workspace),
        trials: Math.min(workspace.trials, 30_000),
      });
      setLoadoutOpt(res);
    } catch (err) {
      setError(String(err));
    } finally {
      setLoadingLoadouts(false);
    }
  };

  const handleRunTournament = async (forceRecompute: boolean) => {
    if (!bootstrap?.synced) return;
    setLoadingTournament(true);
    setError(null);
    try {
      const res = await api.runTournament(forceRecompute, 6_000);
      setTournament(res);
    } catch (err) {
      setError(String(err));
    } finally {
      setLoadingTournament(false);
    }
  };

  const handleBenchmark = async () => {
    if (!bootstrap?.synced) return;
    setLoadingBench(true);
    setError(null);
    try {
      const res = await api.runBenchmark(500_000);
      setBenchmark(res);
    } catch (err) {
      setError(String(err));
    } finally {
      setLoadingBench(false);
    }
  };

  const handleExportSnapshot = async () => {
    try {
      const json = await api.exportSnapshotJson();
      const blob = new Blob([json], { type: "application/json" });
      const url = URL.createObjectURL(blob);
      const a = document.createElement("a");
      a.href = url;
      a.download = `valsim-snapshot-${new Date().toISOString().slice(0, 10)}.json`;
      a.click();
      URL.revokeObjectURL(url);
    } catch (err) {
      setError(String(err));
    }
  };

  const handleImportFile = async (file: File | undefined) => {
    if (!file) return;
    setError(null);
    try {
      const text = await file.text();
      const updated = await api.importSnapshotJson(text);
      setBootstrap(updated);
      setAnalysis(null);
    } catch (err) {
      setError(String(err));
    }
  };

  const applySwap = async (rec: CounterSwapRecommendation) => {
    if (!workspace) return;
    const nextAgents = [...workspace.team_a.agents] as TeamRoster["agents"];
    const nextLoadouts = [...workspace.team_a.loadouts] as TeamRoster["loadouts"];
    nextAgents[rec.slot] = rec.to_agent_id;
    nextLoadouts[rec.slot] = rec.default_loadout;
    const nextWs: WorkspaceState = {
      ...workspace,
      team_a: { agents: nextAgents, loadouts: nextLoadouts },
    };
    await persistWorkspace(nextWs);
    await handleAnalyze(nextWs);
  };

  const loadMetaComp = async (side: "A" | "B", comp: MetaComp) => {
    if (!workspace || !dataset) return;
    const loadouts = comp.agents.map((id) => {
      const a = dataset.agents.find((agent) => agent.id === id);
      return a ? defaultMetaLoadout(a) : { eco: 0, full_buy: 0 };
    }) as TeamRoster["loadouts"];
    const roster: TeamRoster = { agents: [...comp.agents] as TeamRoster["agents"], loadouts };
    const nextWs =
      side === "A" ? { ...workspace, team_a: roster } : { ...workspace, team_b: roster };
    await persistWorkspace(nextWs);
  };

  const progressPct =
    syncProgress && syncProgress.total > 0
      ? Math.round((syncProgress.completed / syncProgress.total) * 100)
      : 0;

  const overrideCount = workspace ? Object.keys(workspace.overrides.agents).length : 0;

  return (
    <Theme theme={neutralTheme} mode={mode}>
      <div className={`val-shell ${mode === "light" ? "val-light" : ""}`}>
        <input
          ref={fileInputRef}
          type="file"
          accept=".json,application/json"
          style={{ display: "none" }}
          onChange={(e) => {
            handleImportFile(e.target.files?.[0]);
            e.target.value = "";
          }}
        />

        <header className="val-topbar">
          <div className="val-brand">
            <div className="val-wordmark">
              VAL<span>/</span>SIM
            </div>
            <div className="val-meta-strip">
              <span>{isNative ? "NATIVE" : "WASM"}</span>
              {dataset ? (
                <>
                  <span>/</span>
                  <span>{dataset.agents.length} AGENTS</span>
                  <span>/</span>
                  <span>{dataset.maps.length} MAPS</span>
                  <span>/</span>
                  <span>MAE {(bootstrap?.calibration_avg_mae ?? 0).toFixed(2)}%</span>
                </>
              ) : (
                <>
                  <span>/</span>
                  <span>UNSYNCED</span>
                </>
              )}
            </div>
          </div>

          <div className="val-controls">
            {workspace && dataset && (
              <>
                <select
                  className="val-select"
                  aria-label="Queue"
                  value={workspace.queue}
                  onChange={(e) =>
                    persistWorkspace({
                      ...workspace,
                      queue: e.target.value as Queue,
                      tier: e.target.value === "Unrated" ? "All" : workspace.tier,
                    })
                  }
                >
                  <option value="Competitive">Competitive</option>
                  <option value="Unrated">Unrated</option>
                </select>

                <select
                  className="val-select"
                  aria-label="Region"
                  value={workspace.region}
                  onChange={(e) =>
                    persistWorkspace({ ...workspace, region: e.target.value as Region })
                  }
                >
                  {ALL_REGIONS.map((r) => (
                    <option key={r} value={r}>
                      {r}
                    </option>
                  ))}
                </select>

                <select
                  className="val-select"
                  aria-label="Rank Tier"
                  disabled={workspace.queue === "Unrated"}
                  value={workspace.queue === "Unrated" ? "All" : workspace.tier}
                  onChange={(e) =>
                    persistWorkspace({ ...workspace, tier: e.target.value as RankTier })
                  }
                >
                  {ALL_TIERS.map((t) => (
                    <option key={t} value={t}>
                      {t}
                    </option>
                  ))}
                </select>

                <select
                  className="val-select"
                  aria-label="Map"
                  value={workspace.map_id}
                  onChange={(e) => persistWorkspace({ ...workspace, map_id: e.target.value })}
                >
                  {dataset.maps.map((m) => (
                    <option key={m.id} value={m.id}>
                      {m.name} ({m.layout === "ThreeSite" ? "3-Site" : "2-Site"})
                    </option>
                  ))}
                </select>

                <select
                  className="val-select val-mono"
                  aria-label="Simulation Trials"
                  value={workspace.trials}
                  onChange={(e) =>
                    persistWorkspace({ ...workspace, trials: Number(e.target.value) })
                  }
                >
                  <option value={25000}>25,000</option>
                  <option value={60000}>60,000</option>
                  <option value={150000}>150,000</option>
                  <option value={300000}>300,000</option>
                  <option value={500000}>500,000</option>
                </select>
              </>
            )}

            <Button
              size="sm"
              variant="primary"
              label={syncing ? "Syncing" : isNative ? "Sync Valorant" : "Reload Snapshot"}
              isLoading={syncing}
              onClick={handleLiveSync}
            />
            <Button
              size="sm"
              variant="secondary"
              label="Bench 500k"
              isDisabled={!bootstrap?.synced}
              isLoading={loadingBench}
              onClick={handleBenchmark}
            />
            <Button
              size="sm"
              variant="ghost"
              label="Export"
              isDisabled={!bootstrap?.synced}
              onClick={handleExportSnapshot}
            />
            <Button
              size="sm"
              variant="ghost"
              label="Import"
              onClick={() => fileInputRef.current?.click()}
            />
            {workspace && (
              <Button
                size="sm"
                variant="ghost"
                label={mode === "dark" ? "Light" : "Dark"}
                onClick={() =>
                  persistWorkspace({
                    ...workspace,
                    theme: mode === "dark" ? "light" : "dark",
                  })
                }
              />
            )}
          </div>
        </header>

        {error && (
          <div className="val-notice error">
            <span>{error}</span>
            <Button size="sm" variant="ghost" label="Close" onClick={() => setError(null)} />
          </div>
        )}

        {syncing && syncProgress && (
          <div className="val-notice">
            <div style={{ flex: 1 }}>
              <ProgressBar
                label={`${syncProgress.stage.toUpperCase()} / ${syncProgress.message}`}
                value={progressPct}
                max={100}
                hasValueLabel
              />
            </div>
          </div>
        )}

        {benchmark && (
          <div className="val-notice info">
            <div className="val-mono" style={{ fontSize: 12 }}>
              BENCHMARK {benchmark.trials.toLocaleString()} MR12 MATCHES:{" "}
              {Math.round(benchmark.matches_per_sec).toLocaleString()} matches/s /{" "}
              {benchmark.elapsed_ms.toFixed(1)} ms / {benchmark.threads} threads / sample{" "}
              {fmtPct(benchmark.sample_win_rate)}
            </div>
            <Button size="sm" variant="ghost" label="Dismiss" onClick={() => setBenchmark(null)} />
          </div>
        )}

        {!bootstrap?.synced || !dataset || !workspace ? (
          <div className="val-onboard">
            <section className="val-panel">
              <div className="val-panel-header">
                <span className="val-panel-title">
                  {isNative ? "Initial Valorant Sync" : "Load Calibrated Snapshot"}
                </span>
                <span className="val-label">
                  {isNative ? "valorant-api.com" : "snapshot.json"}
                </span>
              </div>
              <div className="val-panel-body">
                <p style={{ margin: "0 0 14px", color: "var(--ink-secondary)" }}>
                  {isNative
                    ? "Fetch live Valorant patch metadata, all playable agents with abilities and icons, standard maps, and 33 Mode/Region/Tier telemetry shards. Results are calibrated and cached locally."
                    : "Load the pre-calibrated Valorant snapshot, or import a portable snapshot JSON bundle offline."}
                </p>
                <div style={{ display: "flex", gap: 8 }}>
                  <Button
                    label={isNative ? "Sync Valorant Data" : "Load Hosted Snapshot"}
                    variant="primary"
                    isLoading={syncing}
                    onClick={handleLiveSync}
                  />
                  <Button
                    label="Import Snapshot JSON"
                    variant="secondary"
                    onClick={() => fileInputRef.current?.click()}
                  />
                </div>
              </div>
            </section>
          </div>
        ) : (
          <div className="val-workbench">
            <aside className="val-rail">
              <RosterPanel
                agents={dataset.agents}
                metaComps={bootstrap.meta_comps}
                teamA={workspace.team_a}
                teamB={workspace.team_b}
                lockedSlots={workspace.locked_slots}
                onChangeTeamA={(team_a) => persistWorkspace({ ...workspace, team_a })}
                onChangeTeamB={(team_b) => persistWorkspace({ ...workspace, team_b })}
                onToggleLock={(slot) => {
                  const locked_slots = [...workspace.locked_slots] as WorkspaceState["locked_slots"];
                  locked_slots[slot] = !locked_slots[slot];
                  persistWorkspace({ ...workspace, locked_slots });
                }}
                onSwapSides={() =>
                  persistWorkspace({
                    ...workspace,
                    team_a: workspace.team_b,
                    team_b: workspace.team_a,
                  })
                }
              />
            </aside>

            <section className="val-workspace">
              <div className="val-status-bar">
                <span>PATCH {dataset.patch_version}</span>
                <span>CACHE {bootstrap.cache_path}</span>
              </div>

              <nav className="val-tabs" aria-label="Analysis Views">
                {(
                  [
                    ["matchup", "Matchup (MR12)"],
                    ["swaps", "Swaps & Optimizer"],
                    ["loadouts", "Loadouts & Agents"],
                    ["tournament", "Meta Tournament"],
                    ["balance", overrideCount > 0 ? `Balance Lab (${overrideCount})` : "Balance Lab"],
                    ["battlepass", "Act Battle Pass"],
                  ] as [ActiveTab, string][]
                ).map(([key, label]) => (
                  <button
                    key={key}
                    type="button"
                    className={`val-tab ${tab === key ? "active" : ""}`}
                    onClick={() => setTab(key)}
                  >
                    {label}
                  </button>
                ))}
              </nav>

              <div className="val-pane">
                {tab === "matchup" && (
                  <MatchupTab
                    analysis={analysis}
                    loading={loadingAnalysis}
                    onRun={() => handleAnalyze()}
                  />
                )}

                {tab === "swaps" && (
                  <SwapsTab
                    agents={dataset.agents}
                    bannedAgents={workspace.banned_agents}
                    autoBanTop4={workspace.auto_ban_top_4}
                    swaps={swaps}
                    compOpt={compOpt}
                    loadingSwaps={loadingSwaps}
                    loadingComp={loadingComp}
                    onToggleBan={(agentId) => {
                      const exists = workspace.banned_agents.includes(agentId);
                      const banned_agents = exists
                        ? workspace.banned_agents.filter((id) => id !== agentId)
                        : [...workspace.banned_agents, agentId];
                      persistWorkspace({ ...workspace, banned_agents });
                    }}
                    onToggleAutoBanTop4={(auto_ban_top_4) =>
                      persistWorkspace({ ...workspace, auto_ban_top_4 })
                    }
                    onRunSwaps={handleRecommendSwaps}
                    onRunFullOpt={handleOptimizeComp}
                    onApplySwap={applySwap}
                    onLoadComp={(roster) => persistWorkspace({ ...workspace, team_a: roster })}
                  />
                )}

                {tab === "loadouts" && (
                  <LoadoutsTab
                    loadoutOpt={loadoutOpt}
                    loading={loadingLoadouts}
                    onRunOptimize={handleOptimizeLoadouts}
                    onEquipAgentLoadout={(slot, selection) => {
                      const nextLoadouts = [...workspace.team_a.loadouts] as TeamRoster["loadouts"];
                      nextLoadouts[slot] = selection;
                      persistWorkspace({
                        ...workspace,
                        team_a: { ...workspace.team_a, loadouts: nextLoadouts },
                      });
                    }}
                    onEquipAllOptimal={(optimal_loadouts) =>
                      persistWorkspace({
                        ...workspace,
                        team_a: { ...workspace.team_a, loadouts: optimal_loadouts },
                      })
                    }
                    onResetAllMeta={() => {
                      const metaLoadouts = workspace.team_a.agents.map((id) => {
                        const a = dataset.agents.find((agent) => agent.id === id);
                        return a ? defaultMetaLoadout(a) : { eco: 0, full_buy: 0 };
                      }) as [
                        AgentLoadoutSelection,
                        AgentLoadoutSelection,
                        AgentLoadoutSelection,
                        AgentLoadoutSelection,
                        AgentLoadoutSelection,
                      ];
                      persistWorkspace({
                        ...workspace,
                        team_a: { ...workspace.team_a, loadouts: metaLoadouts },
                      });
                    }}
                  />
                )}

                {tab === "tournament" && (
                  <TournamentTab
                    result={tournament}
                    loading={loadingTournament}
                    onRun={handleRunTournament}
                    onLoadComp={loadMetaComp}
                  />
                )}

                {tab === "balance" && (
                  <BalanceTab
                    agents={dataset.agents}
                    overrides={workspace.overrides}
                    onChangeOverrides={(overrides) => persistWorkspace({ ...workspace, overrides })}
                  />
                )}

                {tab === "battlepass" && (
                  <BattlePassTab
                    plan={workspace.battle_pass ?? DEFAULT_BATTLE_PASS_PLAN}
                    onChangePlan={(battle_pass) => persistWorkspace({ ...workspace, battle_pass })}
                  />
                )}
              </div>
            </section>
          </div>
        )}
      </div>
    </Theme>
  );
}
