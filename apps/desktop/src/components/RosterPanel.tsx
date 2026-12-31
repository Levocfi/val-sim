import { Button } from "@astryxdesign/core";
import type { Agent, AgentLoadoutSelection, MetaComp, Role, TeamRoster } from "../types";
import { ALL_ROLES, defaultMetaLoadout } from "../types";

interface RosterPanelProps {
  agents: Agent[];
  metaComps: MetaComp[];
  teamA: TeamRoster;
  teamB: TeamRoster;
  lockedSlots: [boolean, boolean, boolean, boolean, boolean];
  onChangeTeamA: (next: TeamRoster) => void;
  onChangeTeamB: (next: TeamRoster) => void;
  onToggleLock: (slot: number) => void;
  onSwapSides: () => void;
}

const ROLE_SHORT: Record<Role, string> = {
  Duelist: "DUE",
  Initiator: "INI",
  Controller: "CTL",
  Sentinel: "SEN",
};

function applyPreset(agents: Agent[], comp: MetaComp): TeamRoster {
  const loadouts = comp.agents.map((id) => {
    const agent = agents.find((a) => a.id === id);
    return agent ? defaultMetaLoadout(agent) : { eco: 0, full_buy: 0 };
  }) as TeamRoster["loadouts"];
  return {
    agents: [...comp.agents] as TeamRoster["agents"],
    loadouts,
  };
}

export function RosterPanel({
  agents,
  metaComps,
  teamA,
  teamB,
  lockedSlots,
  onChangeTeamA,
  onChangeTeamB,
  onToggleLock,
  onSwapSides,
}: RosterPanelProps) {
  const renderTeam = (
    title: string,
    sideClass: "team-a" | "team-b",
    roster: TeamRoster,
    onChange: (next: TeamRoster) => void,
    showLocks: boolean,
  ) => (
    <div className="val-team-block">
      <div className={`val-team-head ${sideClass}`}>
        <span className="val-panel-title">{title}</span>
        <select
          className="val-select"
          aria-label={`${title} preset`}
          defaultValue=""
          onChange={(e) => {
            const comp = metaComps.find((c) => c.id === e.target.value);
            if (!comp) return;
            onChange(applyPreset(agents, comp));
            e.target.value = "";
          }}
        >
          <option value="" disabled>
            Pro meta comp
          </option>
          {metaComps.map((comp) => (
            <option key={comp.id} value={comp.id}>
              {comp.name}
            </option>
          ))}
        </select>
      </div>

      <div>
        {[0, 1, 2, 3, 4].map((slot) => {
          const agentId = roster.agents[slot];
          const agent = agents.find((a) => a.id === agentId);
          const sel = roster.loadouts[slot];

          const setAgent = (nextId: string) => {
            const nextAgent = agents.find((a) => a.id === nextId);
            if (!nextAgent) return;
            const nextAgents = [...roster.agents] as TeamRoster["agents"];
            const nextLoadouts = [...roster.loadouts] as TeamRoster["loadouts"];
            const dupIdx = nextAgents.findIndex((id, i) => i !== slot && id === nextId);
            if (dupIdx !== -1) {
              nextAgents[dupIdx] = nextAgents[slot];
              nextLoadouts[dupIdx] = nextLoadouts[slot];
            }
            nextAgents[slot] = nextId;
            nextLoadouts[slot] = defaultMetaLoadout(nextAgent);
            onChange({ agents: nextAgents, loadouts: nextLoadouts });
          };

          const setLoadout = (patch: Partial<AgentLoadoutSelection>) => {
            const nextLoadouts = [...roster.loadouts] as TeamRoster["loadouts"];
            nextLoadouts[slot] = { ...nextLoadouts[slot], ...patch };
            onChange({ ...roster, loadouts: nextLoadouts });
          };

          return (
            <div key={slot} className="val-slot-row">
              {agent?.portrait_url ? (
                <img className="val-portrait" src={agent.portrait_url} alt={agent.name} />
              ) : (
                <div className="val-portrait" />
              )}

              <div style={{ minWidth: 0 }}>
                <div style={{ display: "flex", alignItems: "center", gap: 6 }}>
                  <span className="val-role-tag">
                    {agent ? ROLE_SHORT[agent.role] : `P${slot + 1}`}
                  </span>
                  <select
                    className="val-select"
                    style={{ flex: 1, minWidth: 0 }}
                    aria-label={`${title} Slot ${slot + 1}`}
                    value={agentId}
                    onChange={(e) => setAgent(e.target.value)}
                  >
                    {ALL_ROLES.map((role) => (
                      <optgroup key={role} label={role}>
                        {agents
                          .filter((a) => a.role === role)
                          .map((candidate) => (
                            <option key={candidate.id} value={candidate.id}>
                              {candidate.name}
                            </option>
                          ))}
                      </optgroup>
                    ))}
                  </select>
                  {showLocks && (
                    <button
                      type="button"
                      className={`val-lock-btn ${lockedSlots[slot] ? "locked" : ""}`}
                      onClick={() => onToggleLock(slot)}
                    >
                      {lockedSlots[slot] ? "LOCKED" : "LOCK"}
                    </button>
                  )}
                </div>

                {agent && (
                  <div className="val-loadout-grid">
                    {[0, 1].map((ecoIdx) => (
                      <button
                        key={`e-${ecoIdx}`}
                        type="button"
                        className={`val-loadout-btn ${sel.eco === ecoIdx ? "active" : ""}`}
                        onClick={() => setLoadout({ eco: ecoIdx })}
                        title={`Eco/Pistol: ${agent.loadouts[ecoIdx].name} - ${agent.loadouts[ecoIdx].description}`}
                      >
                        ECO {agent.loadouts[ecoIdx].name}
                      </button>
                    ))}
                    {[0, 1].map((buyIdx) => (
                      <button
                        key={`b-${buyIdx}`}
                        type="button"
                        className={`val-loadout-btn ${sel.full_buy === buyIdx ? "active" : ""}`}
                        onClick={() => setLoadout({ full_buy: buyIdx })}
                        title={`Full Buy: ${agent.loadouts[2 + buyIdx].name} - ${agent.loadouts[2 + buyIdx].description}`}
                      >
                        BUY {agent.loadouts[2 + buyIdx].name}
                      </button>
                    ))}
                  </div>
                )}
              </div>
            </div>
          );
        })}
      </div>
    </div>
  );

  return (
    <>
      <div className="val-rail-header">
        <span className="val-label">5v5 Flex Draft (No Role Lock)</span>
        <Button size="sm" variant="ghost" label="Swap sides" onClick={onSwapSides} />
      </div>
      {renderTeam("Team A (Yours)", "team-a", teamA, onChangeTeamA, true)}
      {renderTeam("Team B (Enemy)", "team-b", teamB, onChangeTeamB, false)}
    </>
  );
}
