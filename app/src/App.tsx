// Composition: wires the daemon hook to the presentational pane.

import { useDaemon } from "./useDaemon";
import { StreamedPane } from "./StreamedPane";
import { daemonUrlFromLocation } from "./ws-client";

export function App() {
  const url = daemonUrlFromLocation(window.location.search);
  const { status, pingOutcome, output } = useDaemon(url);
  return <StreamedPane status={status} pingOutcome={pingOutcome} output={output} />;
}
