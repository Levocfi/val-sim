import { useEffect, useState } from "react";
import { Badge, Button, Switch } from "@astryxdesign/core";
import { api } from "../api";
import type { BattlePassPlan, BattlePassReport, PaceStatus, ValModePreset } from "../types";
import { DEFAULT_BATTLE_PASS_PLAN } from "../types";

interface BattlePassTabProps {
  plan: BattlePassPlan;
  onChangePlan: (next: BattlePassPlan) => void;
}

const MODE_PRESETS: {
  id: ValModePreset;
  label: string;
  rounds: number;
  minutes: number;
}[] = [
  { id: "Competitive", label: "Comp", rounds: 21, minutes: 36 },
  { id: "Unrated", label: "Unrated", rounds: 21, minutes: 33 },
  { id: "Swiftplay", label: "Swift", rounds: 7.5, minutes: 13 },
  { id: "SpikeRush", label: "Spike", rounds: 5.5, minutes: 8 },
  { id: "TeamDeathmatch", label: "TDM", rounds: 1, minutes: 9 },
  { id: "Deathmatch", label: "DM", rounds: 1, minutes: 7 },
];

const PACE_LABELS: Record<
  PaceStatus,
  { label: string; variant: "success" | "warning" | "error" | "neutral" }
> = {
  Complete: { label: "Complete", variant: "success" },
  GuaranteedByMissions: { label: "Covered by Missions", variant: "success" },
  OnPace: { label: "On Pace", variant: "success" },
  Tight: { label: "Tight Pace", variant: "warning" },
  Behind: { label: "Behind Pace", variant: "error" },
};

const SQUAD_BONUS_LABEL: Record<number, string> = {
  1: "Solo (0%)",
  2: "Duo (+8%)",
  3: "Trio (+12%)",
  4: "4-Stack (+16%)",
  5: "5-Stack (+20%)",
};

function xpForNextTier(currentTier: number): number {
  const next = currentTier + 1;
  if (next <= 1) return 0;
  if (next <= 50) return 2000 + 750 * (next - 2);
  if (next <= 55) return 36500;
  return 0;
}

function clampInt(raw: string, min: number, max: number): number {
  const parsed = Number.parseInt(raw, 10);
  if (!Number.isFinite(parsed)) return min;
  return Math.max(min, Math.min(max, parsed));
}

function clampFloat(raw: string, min: number, max: number): number {
  const parsed = Number.parseFloat(raw);
  if (!Number.isFinite(parsed)) return min;
  return Math.max(min, Math.min(max, parsed));
}

export function BattlePassTab({ plan, onChangePlan }: BattlePassTabProps) {
  const [report, setReport] = useState<BattlePassReport | null>(null);
  const [calcError, setCalcError] = useState<string | null>(null);

  useEffect(() => {
    let active = true;
    api
      .calculateBattlePass(plan)
      .then((res) => {
        if (!active) return;
        setReport(res);
        setCalcError(null);
      })
      .catch((err) => {
        if (!active) return;
        setCalcError(String(err));
      });
    return () => {
      active = false;
    };
  }, [plan]);

  const patch = (next: Partial<BattlePassPlan>) => {
    const merged = { ...plan, ...next };
    const nextCap = xpForNextTier(merged.current_tier);
    if (nextCap === 0) {
      merged.current_tier_xp = 0;
    } else if (merged.current_tier_xp >= nextCap) {
      merged.current_tier_xp = Math.max(0, nextCap - 1);
    }
    onChangePlan(merged);
  };

  const applyMode = (mode: ValModePreset) => {
    const preset = MODE_PRESETS.find((p) => p.id === mode);
    if (!preset) return;
    patch({
      mode_preset: mode,
      avg_rounds_per_match: preset.rounds,
      avg_match_minutes: preset.minutes,
    });
  };

  const nextCost = xpForNextTier(plan.current_tier);
  const paceMeta = report ? PACE_LABELS[report.pace_status] : null;

  const xpRows: [string, number][] = report
    ? [
        ["Today remaining daily checkpoints (1,000 XP each)", report.xp.today_daily_xp],
        ["Future daily checkpoints", report.xp.future_daily_xp],
        ["Active weekly mission backlog", report.xp.backlog_weekly_xp],
        ["Upcoming weekly mission resets", report.xp.future_weekly_xp],
        ["Event & flat bonus XP", report.xp.event_bonus_xp],
      ]
    : [];

  return (
    <>
      {calcError && (
        <div className="val-notice error" style={{ margin: 0 }}>
          <span>{calcError}</span>
        </div>
      )}

      {report && paceMeta && (
        <section className="val-panel">
          <div className="val-panel-header">
            <div style={{ display: "flex", alignItems: "baseline", gap: 14, flexWrap: "wrap" }}>
              <span className="val-big-num">
                {report.games_needed_total.toLocaleString()} GAMES
              </span>
              <Badge label={paceMeta.label} variant={paceMeta.variant} />
              <span className="val-mono val-muted">
                Target Tier {plan.target_tier} / Projected Tier {report.projected_final_tier} (+
                {report.projected_final_tier_xp.toLocaleString()} XP) at{" "}
                {plan.planned_games_per_day.toFixed(1)} games/day
              </span>
            </div>
            <Button
              size="sm"
              variant="ghost"
              label="Reset defaults"
              onClick={() => onChangePlan(DEFAULT_BATTLE_PASS_PLAN)}
            />
          </div>

          <div className="val-kpi-strip">
            <div className="val-kpi-cell">
              <div className="val-label">Required Pace</div>
              <div className="val-stat-val">
                {report.games_per_day.toFixed(2)} /day | {report.games_per_week.toFixed(1)} /wk
              </div>
            </div>
            <div className="val-kpi-cell">
              <div className="val-label">Estimated Time</div>
              <div className="val-stat-val">
                {report.estimated_hours_total.toFixed(1)} hrs (
                {Math.round(report.estimated_minutes_per_day)} min/day)
              </div>
            </div>
            <div className="val-kpi-cell">
              <div className="val-label">Effective Match XP</div>
              <div className="val-stat-val">
                {Math.round(report.effective_xp_per_match).toLocaleString()} XP (
                {report.match_xp_multiplier.toFixed(2)}x)
              </div>
            </div>
            <div className="val-kpi-cell">
              <div className="val-label">
                {report.xp.surplus_xp > 0 ? "Mission Surplus" : "Match XP Remaining"}
              </div>
              <div className="val-stat-val">
                {report.xp.surplus_xp > 0
                  ? `+${report.xp.surplus_xp.toLocaleString()} XP`
                  : `${report.xp.match_xp_needed.toLocaleString()} XP`}
              </div>
            </div>
          </div>
        </section>
      )}

      <div className="val-grid-2">
        <div style={{ display: "flex", flexDirection: "column", gap: 16 }}>
          <section className="val-panel">
            <div className="val-panel-header">
              <span className="val-panel-title">Act Progress & Target</span>
              <div style={{ display: "flex", gap: 4 }}>
                {[30, 40, 50, 55].map((t) => (
                  <Button
                    key={t}
                    size="sm"
                    variant={plan.target_tier === t ? "primary" : "ghost"}
                    label={t === 55 ? "T55 Epi" : `T${t}`}
                    onClick={() => patch({ target_tier: t })}
                  />
                ))}
              </div>
            </div>
            <div className="val-panel-body">
              <div className="val-form-grid">
                <label className="val-field">
                  <span className="val-label">Current Tier (1 to 55)</span>
                  <input
                    className="val-input"
                    type="number"
                    min={1}
                    max={55}
                    value={plan.current_tier}
                    onChange={(e) => patch({ current_tier: clampInt(e.target.value, 1, 55) })}
                  />
                </label>

                <label className="val-field">
                  <span className="val-label">
                    XP Into Current Tier (0 to {Math.max(0, nextCost - 1).toLocaleString()})
                  </span>
                  <input
                    className="val-input"
                    type="number"
                    min={0}
                    max={Math.max(0, nextCost - 1)}
                    step={250}
                    disabled={nextCost === 0}
                    value={plan.current_tier_xp}
                    onChange={(e) =>
                      patch({ current_tier_xp: clampInt(e.target.value, 0, Math.max(0, nextCost - 1)) })
                    }
                  />
                </label>

                <label className="val-field">
                  <span className="val-label">Target Tier (50 Main / 55 Epilogue)</span>
                  <input
                    className="val-input"
                    type="number"
                    min={1}
                    max={55}
                    value={plan.target_tier}
                    onChange={(e) => patch({ target_tier: clampInt(e.target.value, 1, 55) })}
                  />
                </label>

                <label className="val-field">
                  <span className="val-label">Days Left in Act</span>
                  <input
                    className="val-input"
                    type="number"
                    min={1}
                    max={120}
                    value={plan.days_remaining}
                    onChange={(e) => {
                      const days = clampInt(e.target.value, 1, 120);
                      patch({
                        days_remaining: days,
                        future_weekly_resets: Math.floor(Math.max(0, days - 1) / 7),
                      });
                    }}
                  />
                </label>

                <label className="val-field">
                  <span className="val-label">Your Planned Games / Day</span>
                  <input
                    className="val-input"
                    type="number"
                    min={0}
                    max={40}
                    step={0.5}
                    value={plan.planned_games_per_day}
                    onChange={(e) =>
                      patch({ planned_games_per_day: clampFloat(e.target.value, 0, 40) })
                    }
                  />
                </label>

                <label className="val-field">
                  <span className="val-label">Event / Flat Bonus XP</span>
                  <input
                    className="val-input"
                    type="number"
                    min={0}
                    max={500000}
                    step={1000}
                    value={plan.event_bonus_xp}
                    onChange={(e) => patch({ event_bonus_xp: clampInt(e.target.value, 0, 500000) })}
                  />
                </label>
              </div>
              <div className="val-muted" style={{ marginTop: 10 }}>
                Progressive Valorant curve: Tier 2 = 2,000 XP (+750/tier to Tier 50 = 980,000 XP
                total); Epilogue Tiers 51 to 55 = 36,500 XP each (1,162,500 XP total).
              </div>
            </div>
          </section>

          <section className="val-panel">
            <div className="val-panel-header">
              <span className="val-panel-title">Daily Checkpoints & Weekly Missions</span>
              <span className="val-label">Weeklies never expire</span>
            </div>
            <div className="val-panel-body">
              <div className="val-form-grid">
                <label className="val-field">
                  <span className="val-label">Dailies Done Today (0 to 4)</span>
                  <input
                    className="val-input"
                    type="number"
                    min={0}
                    max={4}
                    value={plan.dailies_done_today}
                    onChange={(e) => patch({ dailies_done_today: clampInt(e.target.value, 0, 4) })}
                  />
                </label>

                <label className="val-field">
                  <span className="val-label">Planned Dailies / Day (0 to 4)</span>
                  <input
                    className="val-input"
                    type="number"
                    min={0}
                    max={4}
                    value={plan.planned_dailies_per_day}
                    onChange={(e) =>
                      patch({ planned_dailies_per_day: clampInt(e.target.value, 0, 4) })
                    }
                  />
                </label>

                <label className="val-field">
                  <span className="val-label">Weekly Missions Backlog Left</span>
                  <input
                    className="val-input"
                    type="number"
                    min={0}
                    max={36}
                    value={plan.weekly_missions_backlog_left}
                    onChange={(e) =>
                      patch({ weekly_missions_backlog_left: clampInt(e.target.value, 0, 36) })
                    }
                  />
                </label>

                <label className="val-field">
                  <span className="val-label">Future Weekly Resets</span>
                  <input
                    className="val-input"
                    type="number"
                    min={0}
                    max={15}
                    value={plan.future_weekly_resets}
                    onChange={(e) => patch({ future_weekly_resets: clampInt(e.target.value, 0, 15) })}
                  />
                </label>

                <label className="val-field">
                  <span className="val-label">Planned Missions / Future Week (0 to 3)</span>
                  <input
                    className="val-input"
                    type="number"
                    min={0}
                    max={3}
                    value={plan.planned_missions_per_future_week}
                    onChange={(e) =>
                      patch({ planned_missions_per_future_week: clampInt(e.target.value, 0, 3) })
                    }
                  />
                </label>

                <label className="val-field">
                  <span className="val-label">Avg XP / Weekly Mission</span>
                  <input
                    className="val-input"
                    type="number"
                    min={5000}
                    max={40000}
                    step={500}
                    value={plan.avg_xp_per_weekly_mission}
                    onChange={(e) =>
                      patch({ avg_xp_per_weekly_mission: clampInt(e.target.value, 5000, 40000) })
                    }
                  />
                </label>
              </div>
            </div>
          </section>
        </div>

        <div style={{ display: "flex", flexDirection: "column", gap: 16 }}>
          <section className="val-panel">
            <div className="val-panel-header">
              <span className="val-panel-title">Queue Mode & Stackable Boosts</span>
              <div style={{ display: "flex", gap: 4, flexWrap: "wrap" }}>
                {MODE_PRESETS.map((m) => (
                  <Button
                    key={m.id}
                    size="sm"
                    variant={plan.mode_preset === m.id ? "primary" : "ghost"}
                    label={m.label}
                    onClick={() => applyMode(m.id)}
                  />
                ))}
              </div>
            </div>
            <div className="val-panel-body">
              <div className="val-form-grid">
                <label className="val-field">
                  <span className="val-label">Avg Rounds / Match</span>
                  <input
                    className="val-input"
                    type="number"
                    min={1}
                    max={28}
                    step={0.5}
                    value={plan.avg_rounds_per_match}
                    onChange={(e) =>
                      patch({ avg_rounds_per_match: clampFloat(e.target.value, 1, 28) })
                    }
                  />
                </label>

                <label className="val-field">
                  <span className="val-label">Avg Match Minutes</span>
                  <input
                    className="val-input"
                    type="number"
                    min={1}
                    max={75}
                    step={0.5}
                    value={plan.avg_match_minutes}
                    onChange={(e) =>
                      patch({ avg_match_minutes: clampFloat(e.target.value, 1, 75) })
                    }
                  />
                </label>

                <label className="val-field">
                  <span className="val-label">Expected Win Rate (%)</span>
                  <input
                    className="val-input"
                    type="number"
                    min={0}
                    max={100}
                    step={1}
                    value={plan.win_rate_pct}
                    onChange={(e) => patch({ win_rate_pct: clampFloat(e.target.value, 0, 100) })}
                  />
                </label>

                <label className="val-field">
                  <span className="val-label">Squad Boost Party Size</span>
                  <select
                    className="val-select"
                    value={plan.squad_size}
                    onChange={(e) => patch({ squad_size: clampInt(e.target.value, 1, 5) })}
                  >
                    {[1, 2, 3, 4, 5].map((n) => (
                      <option key={n} value={n}>
                        {SQUAD_BONUS_LABEL[n]}
                      </option>
                    ))}
                  </select>
                </label>
              </div>

              <div className="val-switch-stack">
                <Switch
                  label="Premium Battle Pass Boost (+3% match XP)"
                  value={plan.premium_bp_boost}
                  onChange={(premium_bp_boost) => patch({ premium_bp_boost })}
                />
                <Switch
                  label="Xbox Game Pass Linked (+20% match XP)"
                  value={plan.game_pass_boost}
                  onChange={(game_pass_boost) => patch({ game_pass_boost })}
                />
              </div>
            </div>
          </section>

          {report && (
            <section className="val-panel">
              <div className="val-panel-header">
                <span className="val-panel-title">XP Source Ledger</span>
                <span className="val-label">
                  {report.xp.total_xp_needed.toLocaleString()} XP total needed
                </span>
              </div>
              <table className="val-table">
                <thead>
                  <tr>
                    <th>Source</th>
                    <th style={{ textAlign: "right" }}>XP</th>
                  </tr>
                </thead>
                <tbody>
                  {xpRows.map(([label, xp]) => (
                    <tr key={label}>
                      <td>{label}</td>
                      <td className="val-mono" style={{ textAlign: "right" }}>
                        {xp.toLocaleString()}
                      </td>
                    </tr>
                  ))}
                  <tr>
                    <td>
                      <strong>Total Mission & Bonus XP</strong>
                    </td>
                    <td className="val-pos" style={{ textAlign: "right" }}>
                      {report.xp.total_mission_xp.toLocaleString()}
                    </td>
                  </tr>
                  <tr>
                    <td>
                      <strong>Remaining Match XP Needed</strong>
                    </td>
                    <td
                      className={report.xp.match_xp_needed === 0 ? "val-pos" : "val-mono"}
                      style={{ textAlign: "right", fontWeight: 600 }}
                    >
                      {report.xp.match_xp_needed.toLocaleString()}
                    </td>
                  </tr>
                </tbody>
              </table>
            </section>
          )}
        </div>
      </div>

      {report && (
        <div className="val-grid-2">
          <section className="val-panel">
            <div className="val-panel-header">
              <span className="val-panel-title">What-If Scenarios</span>
              <span className="val-label">Games & hours saved vs current plan</span>
            </div>
            <table className="val-table">
              <thead>
                <tr>
                  <th>Adjustment</th>
                  <th style={{ textAlign: "right" }}>Games</th>
                  <th style={{ textAlign: "right" }}>Saved</th>
                  <th style={{ textAlign: "right" }}>Hours Saved</th>
                </tr>
              </thead>
              <tbody>
                {report.scenarios.map((sc) => (
                  <tr key={sc.id}>
                    <td>{sc.label}</td>
                    <td className="val-mono" style={{ textAlign: "right" }}>
                      {sc.games_needed.toLocaleString()}
                    </td>
                    <td
                      className={sc.games_saved > 0 ? "val-pos" : "val-mono val-muted"}
                      style={{ textAlign: "right" }}
                    >
                      {sc.games_saved > 0 ? `-${sc.games_saved}` : "0"}
                    </td>
                    <td
                      className={sc.hours_saved > 0.05 ? "val-pos" : "val-mono val-muted"}
                      style={{ textAlign: "right" }}
                    >
                      {sc.hours_saved > 0.05 ? `-${sc.hours_saved.toFixed(1)}h` : "0.0h"}
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          </section>

          <section className="val-panel">
            <div className="val-panel-header">
              <span className="val-panel-title">Act Milestone Roadmap</span>
              <span className="val-label">Games & hours from current tier</span>
            </div>
            <table className="val-table">
              <thead>
                <tr>
                  <th>Checkpoint</th>
                  <th style={{ textAlign: "right" }}>Match XP</th>
                  <th style={{ textAlign: "right" }}>Games</th>
                  <th style={{ textAlign: "right" }}>Hours</th>
                </tr>
              </thead>
              <tbody>
                {report.milestones.map((m) => (
                  <tr key={m.tier}>
                    <td style={{ fontWeight: m.tier === plan.target_tier ? 700 : 400 }}>
                      {m.label}
                    </td>
                    <td className="val-mono" style={{ textAlign: "right" }}>
                      {m.match_xp_needed.toLocaleString()}
                    </td>
                    <td className="val-mono" style={{ textAlign: "right" }}>
                      {m.games_needed.toLocaleString()}
                    </td>
                    <td className="val-mono val-muted" style={{ textAlign: "right" }}>
                      {m.estimated_hours.toFixed(1)}h
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          </section>
        </div>
      )}
    </>
  );
}
