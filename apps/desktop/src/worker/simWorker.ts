import init, { ValSimWasm } from "../wasm/valsim_wasm";

type WorkerRequest =
  | { id: number; op: "get_bootstrap_state" }
  | { id: number; op: "import_snapshot_json"; jsonText: string }
  | { id: number; op: "export_snapshot_json" }
  | { id: number; op: "save_workspace"; workspaceJson: string }
  | { id: number; op: "analyze_matchup"; requestJson: string }
  | { id: number; op: "recommend_swaps"; requestJson: string }
  | { id: number; op: "optimize_comp"; requestJson: string }
  | { id: number; op: "optimize_loadouts"; requestJson: string }
  | { id: number; op: "search_compendium"; filterJson: string }
  | { id: number; op: "run_tournament"; forceRecompute: boolean; trialsPerPair: number }
  | { id: number; op: "run_benchmark"; trials: number }
  | { id: number; op: "calculate_battle_pass"; planJson: string };

let simPromise: Promise<ValSimWasm> | null = null;

function getSim(): Promise<ValSimWasm> {
  if (!simPromise) {
    simPromise = init().then(() => new ValSimWasm());
  }
  return simPromise;
}

self.onmessage = async (event: MessageEvent<WorkerRequest>) => {
  const msg = event.data;
  try {
    const sim = await getSim();
    let result: string;
    switch (msg.op) {
      case "get_bootstrap_state":
        result = sim.get_bootstrap_state();
        break;
      case "import_snapshot_json":
        result = sim.import_snapshot_json(msg.jsonText);
        break;
      case "export_snapshot_json":
        result = sim.export_snapshot_json();
        break;
      case "save_workspace":
        result = sim.save_workspace(msg.workspaceJson);
        break;
      case "analyze_matchup":
        result = sim.analyze_matchup(msg.requestJson);
        break;
      case "recommend_swaps":
        result = sim.recommend_swaps(msg.requestJson);
        break;
      case "optimize_comp":
        result = sim.optimize_comp(msg.requestJson);
        break;
      case "optimize_loadouts":
        result = sim.optimize_loadouts(msg.requestJson);
        break;
      case "search_compendium":
        result = sim.search_compendium(msg.filterJson);
        break;
      case "run_tournament":
        result = sim.run_tournament(msg.forceRecompute, msg.trialsPerPair);
        break;
      case "run_benchmark":
        result = sim.run_benchmark(msg.trials);
        break;
      case "calculate_battle_pass":
        result = sim.calculate_battle_pass(msg.planJson);
        break;
    }
    self.postMessage({ id: msg.id, ok: true, result });
  } catch (err) {
    self.postMessage({
      id: msg.id,
      ok: false,
      error: err instanceof Error ? err.message : String(err),
    });
  }
};
