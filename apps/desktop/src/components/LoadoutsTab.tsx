import { useEffect, useState } from "react";
import { Badge, Button, TextInput } from "@astryxdesign/core";
import { api } from "../api";
import type {
  AgentCompendiumEntry,
  AgentLoadoutSelection,
  Role,
  TeamLoadoutOptimizationResult,
} from "../types";
import { decodeFlagLabels, fmtDelta, fmtPct } from "../types";

interface LoadoutsTabProps {
  loadoutOpt: TeamLoadoutOptimizationResult | null;
  loading: boolean;
  onRunOptimize: () => void;
  onEquipAgentLoadout: (slot: number, selection: AgentLoadoutSelection) => void;
  onEquipAllOptimal: (
    loadouts: [
      AgentLoadoutSelection,
      AgentLoadoutSelection,
      AgentLoadoutSelection,
      AgentLoadoutSelection,
      AgentLoadoutSelection,
    ],
  ) => void;
  onResetAllMeta: () => void;
}

export function LoadoutsTab({
  loadoutOpt,
  loading,
  onRunOptimize,
  onEquipAgentLoadout,
  onEquipAllOptimal,
  onResetAllMeta,
}: LoadoutsTabProps) {
  const [roleFilter, setRoleFilter] = useState<Role | null>(null);
  const [query, setQuery] = useState("");
  const [compendium, setCompendium] = useState<AgentCompendiumEntry[]>([]);

  useEffect(() => {
    let active = true;
    api
      .searchCompendium({ role: roleFilter, query })
      .then((entries) => {
        if (active) setCompendium(entries);
      })
      .catch(() => {
        if (active) setCompendium([]);
      });
    return () => {
      active = false;
    };
  }, [roleFilter, query]);

  return (
    <>
      <section className="val-panel">
        <div className="val-panel-header">
          <span className="val-panel-title">Team Buy & Loadout Optimizer (20 Builds CRN)</span>
          <div style={{ display: "flex", gap: 8, flexWrap: "wrap" }}>
            <Button
              size="sm"
              label="Optimize loadouts"
              variant="primary"
              isLoading={loading}
              onClick={onRunOptimize}
            />
            {loadoutOpt && (
              <Button
                size="sm"
                label="Equip all optimal"
                variant="secondary"
                onClick={() => onEquipAllOptimal(loadoutOpt.optimal_loadouts)}
              />
            )}
            <Button size="sm" label="Reset to meta" variant="ghost" onClick={onResetAllMeta} />
          </div>
        </div>

        {loadoutOpt ? (
          <div className="val-kpi-strip">
            <div className="val-kpi-cell">
              <div className="val-label">Current Loadouts</div>
              <div className="val-stat-val">{fmtPct(loadoutOpt.current_win_rate)}</div>
            </div>
            <div className="val-kpi-cell">
              <div className="val-label">Optimal Counter Loadouts</div>
              <div className="val-stat-val">{fmtPct(loadoutOpt.optimal_win_rate)}</div>
            </div>
            <div className="val-kpi-cell">
              <div className="val-label">Team Loadout Swing</div>
              <div
                className={`val-stat-val ${loadoutOpt.total_loadout_swing >= 0 ? "val-pos" : "val-neg"}`}
              >
                {fmtDelta(loadoutOpt.total_loadout_swing)}
              </div>
            </div>
            <div className="val-kpi-cell">
              <div className="val-label">Counter Deviations / Time</div>
              <div className="val-stat-val">
                {loadoutOpt.deviations_from_meta} / 5 ({loadoutOpt.elapsed_ms.toFixed(0)} ms)
              </div>
            </div>
          </div>
        ) : (
          <div className="val-panel-body">
            <span className="val-muted">
              Evaluates all 4 [Eco/Pistol, Full-Buy] stances per agent using CRN MR12 matches with
              half-swap economy modeling.
            </span>
          </div>
        )}
      </section>

      {loadoutOpt && (
        <div className="val-grid-2">
          {loadoutOpt.agents.map((agent) => (
            <section key={agent.agent_id} className="val-panel">
              <div className="val-panel-header">
                <div style={{ display: "flex", alignItems: "center", gap: 8 }}>
                  <span className="val-panel-title">{agent.agent_name}</span>
                  <Badge
                    label={agent.is_counter_build ? "Counter" : "Meta"}
                    variant={agent.is_counter_build ? "warning" : "neutral"}
                  />
                </div>
                <Button
                  size="sm"
                  variant="primary"
                  label="Equip optimal"
                  onClick={() => onEquipAgentLoadout(agent.slot, agent.optimal)}
                />
              </div>

              <div className="val-panel-body">
                <div className="val-mono" style={{ fontSize: 12 }}>
                  ECO {agent.optimal_eco_name} ({fmtDelta(agent.eco_delta_wr)}) | BUY{" "}
                  {agent.optimal_buy_name} ({fmtDelta(agent.buy_delta_wr)})
                </div>
                <div className="val-muted" style={{ marginTop: 4 }}>
                  {agent.phase_note}
                </div>
                <ul className="val-list" style={{ marginTop: 8 }}>
                  {agent.justification_bullets.map((b, i) => (
                    <li key={`j-${i}`}>{b}</li>
                  ))}
                  {agent.switch_triggers.map((t, i) => (
                    <li key={`s-${i}`}>{t}</li>
                  ))}
                </ul>
              </div>

              <table className="val-table">
                <thead>
                  <tr>
                    <th>Loadout Pair</th>
                    <th>WR</th>
                    <th>Delta</th>
                    <th />
                  </tr>
                </thead>
                <tbody>
                  {agent.ranked_builds.map((b, idx) => (
                    <tr key={idx}>
                      <td>
                        {b.eco_name} + {b.full_buy_name}
                        {b.is_meta_default && (
                          <span className="val-label" style={{ marginLeft: 8 }}>
                            META
                          </span>
                        )}
                      </td>
                      <td className="val-mono">{fmtPct(b.win_rate_a)}</td>
                      <td className={b.delta_vs_current >= 0 ? "val-pos" : "val-neg"}>
                        {fmtDelta(b.delta_vs_current)}
                      </td>
                      <td>
                        <Button
                          size="sm"
                          variant="ghost"
                          label="Equip"
                          onClick={() => onEquipAgentLoadout(agent.slot, b.selection)}
                        />
                      </td>
                    </tr>
                  ))}
                </tbody>
              </table>
            </section>
          ))}
        </div>
      )}

      <section className="val-panel">
        <div className="val-panel-header">
          <div>
            <span className="val-panel-title">Agent Abilities & Loadout Compendium</span>
            <span className="val-label" style={{ marginLeft: 10 }}>
              {compendium.length} agents
            </span>
          </div>
          <div style={{ display: "flex", gap: 6, alignItems: "center", flexWrap: "wrap" }}>
            {([null, "Duelist", "Initiator", "Controller", "Sentinel"] as (Role | null)[]).map(
              (r) => (
                <Button
                  key={r ?? "All"}
                  size="sm"
                  variant={roleFilter === r ? "primary" : "ghost"}
                  label={r ?? "All"}
                  onClick={() => setRoleFilter(r)}
                />
              ),
            )}
            <div style={{ width: 240 }}>
              <TextInput
                label="Filter agents"
                isLabelHidden
                placeholder="Filter agent, ability, loadout, tag"
                value={query}
                onChange={(val) => setQuery(val)}
              />
            </div>
          </div>
        </div>

        <div className="val-panel-body" style={{ display: "flex", flexDirection: "column", gap: 14 }}>
          {compendium.length === 0 ? (
            <span className="val-muted">No agents match the active filter.</span>
          ) : (
            compendium.map((entry) => (
              <div
                key={entry.agent_id}
                style={{
                  border: "1px solid var(--rule)",
                  background: "var(--bg-canvas)",
                }}
              >
                <div
                  style={{
                    display: "flex",
                    alignItems: "center",
                    justifyContent: "space-between",
                    gap: 10,
                    padding: "8px 12px",
                    borderBottom: "1px solid var(--rule)",
                    background: "var(--bg-inset)",
                  }}
                >
                  <div style={{ display: "flex", alignItems: "center", gap: 10 }}>
                    {entry.portrait_url && (
                      <img
                        className="val-portrait"
                        src={entry.portrait_url}
                        alt={entry.agent_name}
                      />
                    )}
                    <div>
                      <strong style={{ marginRight: 8 }}>{entry.agent_name}</strong>
                      <span className="val-role-tag">{entry.role}</span>
                    </div>
                  </div>
                  <span className="val-label">{entry.playstyle_tags.join(" / ")}</span>
                </div>

                {entry.abilities.length > 0 && (
                  <div className="val-ability-strip">
                    {entry.abilities.map((ab) => (
                      <div key={`${ab.slot}-${ab.name}`} className="val-ability-cell">
                        {ab.icon_url && (
                          <img className="val-ability-icon" src={ab.icon_url} alt={ab.name} />
                        )}
                        <div style={{ minWidth: 0 }}>
                          <div style={{ fontSize: 12, fontWeight: 600 }}>
                            {ab.name}{" "}
                            <span className="val-label" style={{ marginLeft: 4 }}>
                              {ab.slot}
                            </span>
                          </div>
                          <div className="val-muted" style={{ fontSize: 11.5, marginTop: 2 }}>
                            {ab.description}
                          </div>
                        </div>
                      </div>
                    ))}
                  </div>
                )}

                <div className="val-grid-2" style={{ gap: 0 }}>
                  {entry.loadouts.map((opt) => {
                    const granted = decodeFlagLabels(opt.granted_flags);
                    return (
                      <div
                        key={`${opt.stage}-${opt.slot}`}
                        style={{
                          padding: 12,
                          borderRight: "1px solid var(--rule)",
                          borderBottom: "1px solid var(--rule)",
                        }}
                      >
                        <div style={{ display: "flex", alignItems: "center", gap: 8, flexWrap: "wrap" }}>
                          <strong>{opt.name}</strong>
                          <span className="val-role-tag">
                            {opt.stage === "EcoPistol" ? "Eco/Pistol" : "Full Buy"}
                          </span>
                          <Badge
                            label={opt.is_meta ? "Meta" : "Counter"}
                            variant={opt.is_meta ? "neutral" : "warning"}
                          />
                          <span className="val-label">{opt.archetype}</span>
                        </div>

                        <div style={{ fontSize: 12.5, marginTop: 6 }}>{opt.description}</div>

                        <div
                          className="val-mono"
                          style={{ fontSize: 11, color: "var(--ink-muted)", marginTop: 6 }}
                        >
                          ENTRY {opt.delta.entry_power.toFixed(1)} | FB{" "}
                          {opt.delta.first_blood.toFixed(1)} | ANCHOR{" "}
                          {opt.delta.anchor_power.toFixed(1)} | UTIL{" "}
                          {opt.delta.util_impact.toFixed(1)} | ECO{" "}
                          {opt.delta.eco_resilience.toFixed(1)}
                          {granted.length > 0 ? ` | FLAGS ${granted.join(", ")}` : ""}
                        </div>

                        <dl className="val-dl">
                          <dt>Against</dt>
                          <dd>{opt.guide.best_against.join("; ")}</dd>
                          <dt>With</dt>
                          <dd>{opt.guide.best_with.join("; ")}</dd>
                          <dt>Maps</dt>
                          <dd>{opt.guide.best_maps.join("; ")}</dd>
                          <dt>Avoid</dt>
                          <dd>{opt.guide.avoid_when.join("; ")}</dd>
                          <dt>Rule</dt>
                          <dd>{opt.guide.decision_rule}</dd>
                        </dl>
                      </div>
                    );
                  })}
                </div>
              </div>
            ))
          )}
        </div>
      </section>
    </>
  );
}
