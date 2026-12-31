import { Badge, Button, Switch } from "@astryxdesign/core";
import type {
  Agent,
  CounterSwapRecommendation,
  FullCompOptimizationResult,
  TeamRoster,
} from "../types";
import { fmtDelta, fmtPct } from "../types";

interface SwapsTabProps {
  agents: Agent[];
  bannedAgents: string[];
  autoBanTop4: boolean;
  swaps: CounterSwapRecommendation[];
  compOpt: FullCompOptimizationResult | null;
  loadingSwaps: boolean;
  loadingComp: boolean;
  onToggleBan: (agentId: string) => void;
  onToggleAutoBanTop4: (enabled: boolean) => void;
  onRunSwaps: () => void;
  onRunFullOpt: () => void;
  onApplySwap: (rec: CounterSwapRecommendation) => void;
  onLoadComp: (roster: TeamRoster) => void;
}

export function SwapsTab({
  agents,
  bannedAgents,
  autoBanTop4,
  swaps,
  compOpt,
  loadingSwaps,
  loadingComp,
  onToggleBan,
  onToggleAutoBanTop4,
  onRunSwaps,
  onRunFullOpt,
  onApplySwap,
  onLoadComp,
}: SwapsTabProps) {
  const agentName = (id: string) => agents.find((a) => a.id === id)?.name ?? id;

  return (
    <>
      <section className="val-panel">
        <div className="val-panel-header">
          <span className="val-panel-title">Ban & Lock Constraints</span>
          <div style={{ display: "flex", gap: 8 }}>
            <Button
              size="sm"
              label="Rank swaps"
              variant="primary"
              isLoading={loadingSwaps}
              onClick={onRunSwaps}
            />
            <Button
              size="sm"
              label="Optimize full comp"
              variant="secondary"
              isLoading={loadingComp}
              onClick={onRunFullOpt}
            />
          </div>
        </div>
        <div className="val-panel-body">
          <div style={{ display: "flex", alignItems: "center", gap: 16, flexWrap: "wrap" }}>
            <Switch
              label="Auto-exclude top 4 highest-priority agents in active shard"
              value={autoBanTop4}
              onChange={onToggleAutoBanTop4}
            />
            <select
              className="val-select"
              aria-label="Exclude agent"
              defaultValue=""
              onChange={(e) => {
                if (e.target.value) onToggleBan(e.target.value);
                e.target.value = "";
              }}
            >
              <option value="" disabled>
                Exclude agent
              </option>
              {agents
                .filter((a) => !bannedAgents.includes(a.id))
                .map((a) => (
                  <option key={a.id} value={a.id}>
                    {a.name} ({a.role})
                  </option>
                ))}
            </select>
          </div>

          {bannedAgents.length > 0 && (
            <div style={{ display: "flex", flexWrap: "wrap", gap: 6, marginTop: 10 }}>
              {bannedAgents.map((id) => (
                <Button
                  key={id}
                  size="sm"
                  variant="destructive"
                  label={`Restore ${agentName(id)}`}
                  onClick={() => onToggleBan(id)}
                />
              ))}
            </div>
          )}
        </div>
      </section>

      {compOpt && (
        <div className="val-grid-2">
          {[
            { title: "Best Counter Comp", data: compOpt.best_counter, variant: "success" as const },
            { title: "Worst Trap Comp", data: compOpt.worst_trap, variant: "error" as const },
          ].map(({ title, data, variant }) => (
            <section key={title} className="val-panel">
              <div className="val-panel-header">
                <div>
                  <span className="val-panel-title">{title}</span>
                  <span className="val-label" style={{ marginLeft: 10 }}>
                    {data.archetype_label}
                  </span>
                </div>
                <div style={{ display: "flex", alignItems: "center", gap: 8 }}>
                  <Badge
                    label={`${fmtPct(data.win_rate_a)} (${fmtDelta(data.delta_vs_current)})`}
                    variant={variant}
                  />
                  {variant === "success" && (
                    <Button
                      size="sm"
                      variant="primary"
                      label="Load Team A"
                      onClick={() => onLoadComp(data.roster)}
                    />
                  )}
                </div>
              </div>
              <div className="val-panel-body">
                <div className="val-mono" style={{ fontSize: 12.5, fontWeight: 600 }}>
                  {data.roster.agents.map(agentName).join(" / ")}
                </div>
                <ul className="val-list" style={{ marginTop: 8 }}>
                  {data.highlights.map((note, idx) => (
                    <li key={idx}>{note}</li>
                  ))}
                </ul>
              </div>
            </section>
          ))}
        </div>
      )}

      <section className="val-panel">
        <div className="val-panel-header">
          <span className="val-panel-title">Counter-Swap Ranking (CRN Paired)</span>
          <span className="val-label">{swaps.length} candidates</span>
        </div>
        {swaps.length === 0 ? (
          <div className="val-panel-body">
            <span className="val-muted">
              Run Rank swaps to evaluate every legal single-agent replacement across unlocked slots.
            </span>
          </div>
        ) : (
          <table className="val-table">
            <thead>
              <tr>
                <th>Role</th>
                <th>Replacement</th>
                <th>Projected</th>
                <th>Delta</th>
                <th>Shard WR / PR / Prio</th>
                <th>Tactical Notes</th>
                <th />
              </tr>
            </thead>
            <tbody>
              {swaps.map((rec) => (
                <tr key={`${rec.slot}-${rec.to_agent_id}`}>
                  <td>
                    <span className="val-role-tag">{rec.role}</span>
                  </td>
                  <td>
                    <strong>
                      {rec.from_agent_name} to {rec.to_agent_name}
                    </strong>
                    {rec.ban_warning && (
                      <div style={{ marginTop: 4 }}>
                        <Badge label={rec.ban_warning} variant="warning" />
                      </div>
                    )}
                  </td>
                  <td className="val-mono">{fmtPct(rec.projected_win_rate)}</td>
                  <td className={rec.delta_win_rate >= 0 ? "val-pos" : "val-neg"}>
                    {fmtDelta(rec.delta_win_rate)}
                  </td>
                  <td className="val-mono">
                    {rec.live_win_rate.toFixed(1)}% / {rec.live_pick_rate.toFixed(1)}% /{" "}
                    {rec.live_ban_rate.toFixed(1)}%
                  </td>
                  <td>
                    <div>{rec.primary_reason}</div>
                    <div className="val-muted">{rec.secondary_reason}</div>
                  </td>
                  <td>
                    <Button
                      size="sm"
                      variant="primary"
                      label="Apply"
                      onClick={() => onApplySwap(rec)}
                    />
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
        )}
      </section>
    </>
  );
}
