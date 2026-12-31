import { Button } from "@astryxdesign/core";
import type { MetaComp, MetaTournamentResult } from "../types";
import { fmtPct } from "../types";

interface TournamentTabProps {
  result: MetaTournamentResult | null;
  loading: boolean;
  onRun: (forceRecompute: boolean) => void;
  onLoadComp: (side: "A" | "B", comp: MetaComp) => void;
}

export function TournamentTab({ result, loading, onRun, onLoadComp }: TournamentTabProps) {
  return (
    <>
      <section className="val-panel">
        <div className="val-panel-header">
          <div>
            <span className="val-panel-title">12-Comp Pro Meta Round-Robin Tournament</span>
            {result && (
              <span className="val-label" style={{ marginLeft: 10 }}>
                {result.total_matches_simulated.toLocaleString()} matches /{" "}
                {result.elapsed_ms.toFixed(0)} ms
              </span>
            )}
          </div>
          <div style={{ display: "flex", gap: 8 }}>
            <Button
              size="sm"
              label={result ? "Load / Run" : "Run 12x12 tournament"}
              variant="primary"
              isLoading={loading}
              onClick={() => onRun(false)}
            />
            <Button
              size="sm"
              label="Force recompute"
              variant="secondary"
              isLoading={loading}
              onClick={() => onRun(true)}
            />
          </div>
        </div>
        {!result && (
          <div className="val-panel-body">
            <span className="val-muted">
              Simulates 132 pairwise MR12 matchups across the active map, queue, region, rank tier,
              and balance overrides. Cached automatically by state fingerprint.
            </span>
          </div>
        )}
      </section>

      {result && (
        <>
          <section className="val-panel">
            <div className="val-panel-header">
              <span className="val-panel-title">Standings (1 to 12)</span>
              <span className="val-label">Avg win rate vs field</span>
            </div>
            <table className="val-table">
              <thead>
                <tr>
                  <th>Rank</th>
                  <th>Composition</th>
                  <th>Archetype</th>
                  <th>Avg WR</th>
                  <th>Best Matchup</th>
                  <th>Worst Matchup</th>
                  <th>Load</th>
                </tr>
              </thead>
              <tbody>
                {result.standings.map((row) => (
                  <tr key={row.comp.id}>
                    <td className="val-mono" style={{ fontWeight: 600 }}>
                      {row.rank}
                    </td>
                    <td>
                      <strong>{row.comp.name}</strong>
                      <div className="val-mono val-muted">{row.comp.agents.join(" / ")}</div>
                    </td>
                    <td>
                      <span className="val-role-tag">{row.comp.archetype}</span>
                    </td>
                    <td className={row.avg_win_rate >= 0.5 ? "val-pos" : "val-neg"}>
                      {fmtPct(row.avg_win_rate)}
                    </td>
                    <td>
                      {row.best_matchup_name}{" "}
                      <span className="val-mono">({fmtPct(row.best_matchup_wr, 1)})</span>
                    </td>
                    <td>
                      {row.worst_matchup_name}{" "}
                      <span className="val-mono">({fmtPct(row.worst_matchup_wr, 1)})</span>
                    </td>
                    <td>
                      <div style={{ display: "flex", gap: 6 }}>
                        <Button
                          size="sm"
                          variant="secondary"
                          label="Team A"
                          onClick={() => onLoadComp("A", row.comp)}
                        />
                        <Button
                          size="sm"
                          variant="ghost"
                          label="Team B"
                          onClick={() => onLoadComp("B", row.comp)}
                        />
                      </div>
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          </section>

          <section className="val-panel">
            <div className="val-panel-header">
              <span className="val-panel-title">12x12 Head-to-Head Matrix</span>
              <span className="val-label">Row comp win rate vs column comp</span>
            </div>
            <div style={{ overflowX: "auto" }}>
              <table className="val-matrix">
                <thead>
                  <tr>
                    <th style={{ textAlign: "left" }}>Comp</th>
                    {result.standings.map((s) => (
                      <th key={s.comp.id}>{s.rank}</th>
                    ))}
                  </tr>
                </thead>
                <tbody>
                  {result.standings.map((row, i) => (
                    <tr key={row.comp.id}>
                      <th style={{ textAlign: "left", whiteSpace: "nowrap" }}>
                        {row.rank}. {row.comp.name}
                      </th>
                      {result.matrix[i].map((wr, j) => {
                        if (i === j) {
                          return (
                            <td key={j} className="val-muted">
                              -
                            </td>
                          );
                        }
                        const bg =
                          wr >= 0.55
                            ? "var(--pos-tint)"
                            : wr <= 0.45
                              ? "var(--neg-tint)"
                              : "transparent";
                        return (
                          <td key={j} style={{ background: bg }}>
                            {(wr * 100).toFixed(1)}
                          </td>
                        );
                      })}
                    </tr>
                  ))}
                </tbody>
              </table>
            </div>
          </section>
        </>
      )}
    </>
  );
}
