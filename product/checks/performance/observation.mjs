// Why: Component names can change when bundled. The pinned React DOM retains the mounted drawing reference.
export function observeDrawing(surface) {
  const host = surface.parentElement;
  const keys = Object.keys(host).filter(key => key.startsWith("__reactFiber$"));
  if (keys.length !== 1) throw Error("Missing mounted drawing");
  let node = host[keys[0]];
  while (node && !node.memoizedProps?.drawing?.current) node = node.return;
  const ref = node?.memoizedProps.drawing;
  const drawing = ref?.current;
  const resource = drawing?.resource;
  const options = resource?.options;
  const original = options?.onAfterMainFrame;
  if (typeof original !== "function" || resource.renderer.domElement !== surface || resource.resultColours) {
    throw Error("Expected a fresh drawing with a submission callback");
  }
  const generation = resource.contextSnapshot.generation;
  let latest, table, series, invalid;
  function settings() {
    if (invalid) throw Error(invalid);
    if (ref.current !== drawing || drawing.resource !== resource || resource.renderer.domElement !== surface ||
        resource.contextSnapshot.generation !== generation || options.onAfterMainFrame !== submitted) {
      throw Error("Replaced rack drawing");
    }
    return {grid:resource.gridVisible, labels:typeof resource.overlayLabelUpdater === "function"};
  }
  function submitted(current, at, sequence, info) {
    original.call(this, current, at, sequence, info);
    // Why: An invalid observation fails the driver without throwing into the renderer.
    if (current !== resource || sequence !== resource.submissionSequence) invalid = "Wrong submission";
    table = resource.resultColours;
    latest = {at, sequence, revision:drawing.index?.revision, colours:table?.size ?? 0,
      grid:resource.gridVisible, labels:typeof resource.overlayLabelUpdater === "function"};
    if (series) {
      if (!latest.grid || !latest.labels || !latest.colours) invalid = "Missing normal result drawing";
      series.submitted(at, sequence, latest.revision, resource.camera.matrixWorldInverse.elements);
    }
  }
  options.onAfterMainFrame = submitted;
  return {
    settings,
    sequence: () => resource.submissionSequence,
    result(before, caseOnly = false) {
      settings();
      const current = latest?.sequence > before && latest.sequence === resource.submissionSequence &&
        latest.grid && latest.labels && table === resource.resultColours;
      if (!current || (caseOnly ? table !== null : latest.colours < 1)) return null;
      return latest;
    },
    turning(value) { series = value; },
    close() { if (options.onAfterMainFrame === submitted) options.onAfterMainFrame = original; },
  };
}
