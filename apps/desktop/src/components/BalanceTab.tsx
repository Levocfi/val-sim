import { useState } from "react";
import { Button } from "@astryxdesign/core";
import type { Agent, AgentOverride, OverrideSet } from "../types";

interface BalanceTabProps {
  agents: Agent[];
  overrides: OverrideSet;
  onChangeOverrides: (next: OverrideSet) => void;
}

export function BalanceTab({ agents, overrides, onChangeOverrides }: BalanceTabProps) {
  const [selectedAgentId, setSelectedAgentId] = useState(agents[0]?.id ?? "");
  const agent = agents.find((a) => a.id === selectedAgentId) ?? agents[0];
  const current: AgentOverride = agent ? overrides.agents[agent.id] ?? {} : {};

  const updateField = (field: keyof AgentOverride, value: number) => {
    if (!agent) return;
    const nextAgent: AgentOverride = { ...current, [field]: value };
    onChangeOverrides({
      agents: { ...overrides.agents, [agent.id]: nextAgent },
    });
  };

  const removeAgentOverride = (agentId: string) => {
    const next = { ...overrides.agents };
    delete next[agentId];
    onChangeOverrides({ agents: next });
  };

  const activeEntries = Object.entries(overrides.agents);

  return (
    <>
      <section className="val-panel">
        <div className="val-panel-header">
          <span className="val-panel-title">Patch Balance Override Editor</span>
          <div style={{ display: "flex", gap: 8, alignItems: "center" }}>
            <select
              className="val-select"
              aria-label="Agent to override"
              value={agent?.id ?? ""}
              onChange={(e) => setSelectedAgentId(e.target.value)}
            >
              {agents.map((a) => (
                <option key={a.id} value={a.id}>
                  {a.name} ({a.role})
                </option>
              ))}
            </select>
            <Button
              size="sm"
              variant="destructive"
              label="Reset all"
              isDisabled={activeEntries.length === 0}
              onClick={() => onChangeOverrides({ agents: {} })}
            />
          </div>
        </div>

        {agent && (
          <div className="val-panel-body" style={{ display: "flex", flexDirection: "column", gap: 12 }}>
            <div className="val-slider-row">
              <span>Entry Power Mult</span>
              <input
                type="range"
                min={0.6}
                max={1.5}
                step={0.02}
                value={current.entry_mult ?? 1.0}
                onChange={(e) => updateField("entry_mult", Number(e.target.value))}
              />
              <span className="val-mono" style={{ textAlign: "right" }}>
                {Math.round((current.entry_mult ?? 1.0) * 100)}%
              </span>
            </div>

            <div className="val-slider-row">
              <span>Anchor Power Mult</span>
              <input
                type="range"
                min={0.6}
                max={1.5}
                step={0.02}
                value={current.anchor_mult ?? 1.0}
                onChange={(e) => updateField("anchor_mult", Number(e.target.value))}
              />
              <span className="val-mono" style={{ textAlign: "right" }}>
                {Math.round((current.anchor_mult ?? 1.0) * 100)}%
              </span>
            </div>

            <div className="val-slider-row">
              <span>Utility Impact Mult</span>
              <input
                type="range"
                min={0.6}
                max={1.5}
                step={0.02}
                value={current.util_mult ?? 1.0}
                onChange={(e) => updateField("util_mult", Number(e.target.value))}
              />
              <span className="val-mono" style={{ textAlign: "right" }}>
                {Math.round((current.util_mult ?? 1.0) * 100)}%
              </span>
            </div>

            <div className="val-slider-row">
              <span>First-Blood Mult</span>
              <input
                type="range"
                min={0.6}
                max={1.5}
                step={0.02}
                value={current.first_blood_mult ?? 1.0}
                onChange={(e) => updateField("first_blood_mult", Number(e.target.value))}
              />
              <span className="val-mono" style={{ textAlign: "right" }}>
                {Math.round((current.first_blood_mult ?? 1.0) * 100)}%
              </span>
            </div>

            <div className="val-slider-row">
              <span>Ultimate Orbs (5 to 10)</span>
              <input
                type="range"
                min={5}
                max={10}
                step={1}
                value={current.ult_orbs ?? agent.stats.ult_orbs}
                onChange={(e) => updateField("ult_orbs", Number(e.target.value))}
              />
              <span className="val-mono" style={{ textAlign: "right" }}>
                {Math.round(current.ult_orbs ?? agent.stats.ult_orbs)} orbs
              </span>
            </div>

            <div className="val-slider-row">
              <span>Base Power Rating</span>
              <input
                type="range"
                min={0.8}
                max={1.25}
                step={0.01}
                value={current.base_power ?? agent.stats.base_power}
                onChange={(e) => updateField("base_power", Number(e.target.value))}
              />
              <span className="val-mono" style={{ textAlign: "right" }}>
                {(current.base_power ?? agent.stats.base_power).toFixed(2)}
              </span>
            </div>
          </div>
        )}
      </section>

      <section className="val-panel">
        <div className="val-panel-header">
          <span className="val-panel-title">Active Overrides</span>
          <span className="val-label">{activeEntries.length} modified</span>
        </div>
        {activeEntries.length === 0 ? (
          <div className="val-panel-body">
            <span className="val-muted">
              No custom overrides active. Running calibrated Valorant agent profiles.
            </span>
          </div>
        ) : (
          <table className="val-table">
            <thead>
              <tr>
                <th>Agent</th>
                <th>Overrides</th>
                <th />
              </tr>
            </thead>
            <tbody>
              {activeEntries.map(([agentId, cfg]) => {
                const name = agents.find((a) => a.id === agentId)?.name ?? agentId;
                const parts: string[] = [];
                if (cfg.entry_mult != null) {
                  parts.push(`ENTRY ${Math.round(cfg.entry_mult * 100)}%`);
                }
                if (cfg.anchor_mult != null) {
                  parts.push(`ANCHOR ${Math.round(cfg.anchor_mult * 100)}%`);
                }
                if (cfg.util_mult != null) {
                  parts.push(`UTIL ${Math.round(cfg.util_mult * 100)}%`);
                }
                if (cfg.first_blood_mult != null) {
                  parts.push(`FB ${Math.round(cfg.first_blood_mult * 100)}%`);
                }
                if (cfg.ult_orbs != null) {
                  parts.push(`ULT ${Math.round(cfg.ult_orbs)} orbs`);
                }
                if (cfg.base_power != null) {
                  parts.push(`PWR ${cfg.base_power.toFixed(2)}`);
                }

                return (
                  <tr key={agentId}>
                    <td style={{ fontWeight: 600 }}>{name}</td>
                    <td className="val-mono">{parts.join(" / ")}</td>
                    <td style={{ textAlign: "right" }}>
                      <Button
                        size="sm"
                        variant="ghost"
                        label="Remove"
                        onClick={() => removeAgentOverride(agentId)}
                      />
                    </td>
                  </tr>
                );
              })}
            </tbody>
          </table>
        )}
      </section>
    </>
  );
}
