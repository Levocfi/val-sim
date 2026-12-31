import { Badge, Button } from "@astryxdesign/core";
import type { MatchupAnalysisResult } from "../types";
import { fmtPct } from "../types";

interface MatchupTabProps {
  analysis: MatchupAnalysisResult | null;
  loading: boolean;
  onRun: () => void;
}

export function MatchupTab({ analysis, loading, onRun }: MatchupTabProps) {
  if (!analysis) {
    return (
      <section className="val-panel">
        <div className="val-panel-header">
          <span className="val-panel-title">5v5 MR12 Matchup Simulation</span>
          <Button label="Run simulation" variant="primary" isLoading={loading} onClick={onRun} />
        </div>
        <div className="val-panel-body">
          <span className="val-muted">
            Select rosters and Eco/Full-Buy stances in the left rail, then run the MR12 simulation
            to inspect match win rate, Attack/Defense split, Pistol conversion, First-Blood rate,
            8-factor attribution, utility coverage, and Iron to Radiant scaling.
          </span>
        </div>
      </section>
    );
  }

  const {
    telemetry,
    verdict,
    attribution,
    profile_a,
    profile_b,
    impact_a,
    impact_b,
    cross_rank_curve,
  } = analysis;

  const verdictVariant =
    verdict === "Favored" ? "success" : verdict === "Countered" ? "error" : "warning";

  const factors: [string, number][] = [
    ["Agent counters", attribution.agent_counters],
    ["Team synergy", attribution.team_synergy],
    ["Map fit", attribution.map_fit],
    ["Tactical RPS", attribution.tactical_rps],
    ["Loadout edge", attribution.loadout_edge],
    ["Utility coverage", attribution.utility_coverage],
    ["Economy & pistol", attribution.economy_pistol],
    ["Firepower & clutch", attribution.firepower_clutch],
  ];

  const maxAbs = Math.max(1.5, ...factors.map(([, val]) => Math.abs(val)));

  return (
    <>
      <section className="val-panel">
        <div className="val-panel-header">
          <div style={{ display: "flex", alignItems: "baseline", gap: 14, flexWrap: "wrap" }}>
            <span className="val-big-num">{fmtPct(telemetry.win_rate_a)}</span>
            <Badge label={verdict} variant={verdictVariant} />
            <span className="val-mono val-muted">
              95% CI [{fmtPct(telemetry.ci_low)}, {fmtPct(telemetry.ci_high)}] / Team B{" "}
              {fmtPct(1 - telemetry.win_rate_a)}
            </span>
          </div>
          <Button label="Run simulation" variant="primary" isLoading={loading} onClick={onRun} />
        </div>

        <div className="val-kpi-strip">
          <div className="val-kpi-cell">
            <div className="val-label">Round / Attack / Defense</div>
            <div className="val-stat-val">
              {fmtPct(telemetry.round_win_rate_a, 1)} / {fmtPct(telemetry.attack_win_rate_a, 1)} /{" "}
              {fmtPct(telemetry.defense_win_rate_a, 1)}
            </div>
          </div>
          <div className="val-kpi-cell">
            <div className="val-label">Pistol / Post-Plant</div>
            <div className="val-stat-val">
              {fmtPct(telemetry.pistol_win_rate_a, 1)} /{" "}
              {fmtPct(telemetry.post_plant_win_rate_a, 1)}
            </div>
          </div>
          <div className="val-kpi-cell">
            <div className="val-label">First Blood (A / B) | Ults</div>
            <div className="val-stat-val">
              {fmtPct(telemetry.first_blood_rate_a, 1)} / {fmtPct(telemetry.first_blood_rate_b, 1)}{" "}
              | {telemetry.avg_ults_a.toFixed(1)}/{telemetry.avg_ults_b.toFixed(1)}
            </div>
          </div>
          <div className="val-kpi-cell">
            <div className="val-label">Throughput / Calibration</div>
            <div className="val-stat-val">
              {Math.round(telemetry.matches_per_sec).toLocaleString()} /s (
              {telemetry.elapsed_ms.toFixed(0)} ms) / MAE {telemetry.calibration_mae.toFixed(2)}%
            </div>
          </div>
        </div>
      </section>

      <div className="val-grid-2">
        <section className="val-panel">
          <div className="val-panel-header">
            <span className="val-panel-title">8-Factor Tactical Attribution</span>
            <span className="val-label">Team A edge</span>
          </div>
          <div className="val-panel-body" style={{ display: "flex", flexDirection: "column", gap: 9 }}>
            {factors.map(([label, value]) => {
              const pctWidth = Math.min(50, (Math.abs(value) / maxAbs) * 50);
              const isPos = value >= 0;
              return (
                <div key={label} className="val-bar-row">
                  <span>{label}</span>
                  <div className="val-div-track">
                    <div className="val-div-center" />
                    <div
                      style={{
                        position: "absolute",
                        top: 0,
                        bottom: 0,
                        left: isPos ? "50%" : `${50 - pctWidth}%`,
                        width: `${pctWidth}%`,
                        background: isPos ? "var(--pos)" : "var(--neg)",
                      }}
                    />
                  </div>
                  <span className={isPos ? "val-pos" : "val-neg"} style={{ textAlign: "right" }}>
                    {isPos ? "+" : ""}
                    {value.toFixed(2)}
                  </span>
                </div>
              );
            })}
          </div>
        </section>

        <section className="val-panel">
          <div className="val-panel-header">
            <span className="val-panel-title">Cross-Rank Curve</span>
            <span className="val-label">Iron to Radiant</span>
          </div>
          <div className="val-panel-body">
            <div className="val-rank-bars">
              {cross_rank_curve.map((pt) => {
                const heightPct = Math.max(8, Math.min(100, (pt.win_rate_a - 0.3) * 250));
                const isFav = pt.win_rate_a >= 0.5;
                return (
                  <div key={pt.tier} className="val-rank-col">
                    <span className="val-mono" style={{ fontSize: 10.5 }}>
                      {fmtPct(pt.win_rate_a, 1)}
                    </span>
                    <div
                      style={{
                        width: "72%",
                        height: `${heightPct}%`,
                        background: isFav ? "var(--pos)" : "var(--neg)",
                      }}
                    />
                    <span className="val-label">{pt.tier.slice(0, 3)}</span>
                  </div>
                );
              })}
            </div>
          </div>
        </section>
      </div>

      <div className="val-grid-2">
        {[
          { title: "Team A Utility & Impact", p: profile_a, impacts: impact_a },
          { title: "Team B Utility & Impact", p: profile_b, impacts: impact_b },
        ].map(({ title, p, impacts }) => (
          <section key={title} className="val-panel">
            <div className="val-panel-header">
              <span className="val-panel-title">{title}</span>
              <div style={{ display: "flex", gap: 6, flexWrap: "wrap", alignItems: "center" }}>
                <Badge label={p.label} variant="neutral" />
                {p.missing_utility.length > 0 && (
                  <Badge label={`Missing: ${p.missing_utility.join(", ")}`} variant="warning" />
                )}
              </div>
            </div>
            <div
              className="val-mono"
              style={{
                padding: "8px 14px",
                borderBottom: "1px solid var(--rule)",
                fontSize: 11.5,
                color: "var(--ink-secondary)",
              }}
            >
              Execute {p.execute_pct.toFixed(0)}% / Default {p.default_pct.toFixed(0)}% / Control{" "}
              {p.control_pct.toFixed(0)}% | ENTRY {p.entry_rating.toFixed(0)} | ANCHOR{" "}
              {p.anchor_rating.toFixed(0)} | UTIL {p.util_rating.toFixed(0)}
            </div>
            <table className="val-table">
              <thead>
                <tr>
                  <th>Agent</th>
                  <th>Net</th>
                  <th>Matchup Notes</th>
                </tr>
              </thead>
              <tbody>
                {impacts.map((agent) => (
                  <tr key={agent.agent_id}>
                    <td style={{ whiteSpace: "nowrap", fontWeight: 600 }}>{agent.agent_name}</td>
                    <td className={agent.net_score >= 0 ? "val-pos" : "val-neg"}>
                      {agent.net_score >= 0 ? "+" : ""}
                      {agent.net_score.toFixed(2)}
                    </td>
                    <td>
                      {agent.counter_notes.length === 0 && agent.synergy_notes.length === 0 ? (
                        <span className="val-muted">Neutral pairwise profile</span>
                      ) : (
                        <ul className="val-list">
                          {agent.counter_notes.map((n, i) => (
                            <li key={`c-${i}`}>{n}</li>
                          ))}
                          {agent.synergy_notes.map((n, i) => (
                            <li key={`s-${i}`}>{n}</li>
                          ))}
                        </ul>
                      )}
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          </section>
        ))}
      </div>
    </>
  );
}
