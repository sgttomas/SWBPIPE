if (report.completed) {
  const work = single(elements(".surfaces"), "workspace");
  const canvas = single(elements(".figure-canvas canvas"), "drawing");
  const replies = document.documentElement.dataset;
  const node = id => single(elements(".figure-labels button").filter(b =>
    nameOf(b) === "Select node " + id + " in drawing"), "drawing label " + id);
  const row = id => single(elements(".run-grid tbody tr").filter(r => text(r.cells[0]) === id), "row " + id);
  function selected() {
    const point = single(elements('.figure-labels button[aria-pressed="true"]'), "selected label");
    const pipe = single(elements('.run-grid tbody tr[aria-selected="true"]'), "selected row");
    reachable(point, "selected node");
    reachable(pipe.cells[0], "selected element");
    return [nameOf(point), text(pipe.cells[0]), getComputedStyle(point).borderTopColor,
      getComputedStyle(pipe).backgroundColor];
  }
  async function command(target, keyboard) {
    replies.action = "";
    if (keyboard) {
      target.focus();
      target.dispatchEvent(new KeyboardEvent("keydown", {bubbles:true, key:"F10", shiftKey:true}));
    } else {
      reachable(target, "row header");
      const {left, top, width, height} = target.getBoundingClientRect();
      target.dispatchEvent(new MouseEvent("contextmenu", {
        bubbles:true, cancelable:true, clientX:left+width/2, clientY:top+height/2, button:2,
      }));
    }
    await until(() => elements('[role="menu"]').length === 1, SETTLE_MS, "surface menu");
    const menu = single(elements('[role="menu"]'), "surface menu");
    const action = single(elements('[data-menu-item-id="select"]',menu), "selection command");
    const title = nameOf(menu), caption = nameOf(action);
    reachable(action, "surface action");
    action.click();
    await until(() => !menu.isConnected && replies.action, SETTLE_MS, "surface reply");
    return [title, caption, replies.action];
  }
  report.identity.surfaces = [];
  for (const [prefix, border, band, nextNode, nextPipe] of [
    ["Choose", "#054a8a", "#00745a", "n2", "p4"], ["Use", "#00745a", "#054a8a", "n4", "p3"],
  ]) {
    replies.menuAction = prefix;
    work.style.setProperty("--canvas-selection", border);
    work.style.setProperty("--selection-band", band);
    const initial = selected();
    replies.viewReply = "";
    const view = await command(canvas, true);
    const chosen = JSON.parse(replies.viewReply);
    const label = node(nextNode);
    reachable(label, "next node");
    label.click();
    await until(() => label.getAttribute("aria-pressed") === "true", SETTLE_MS, "new drawing selection");
    const afterView = selected();
    replies.tableReply = "";
    const table = await command(row(nextPipe).cells[0], false);
    await until(() => row(nextPipe).getAttribute("aria-selected") === "true", SETTLE_MS, "new row selection");
    report.identity.surfaces.push({initial, view, chosen, afterView, table, afterTable:selected(),
      picked:JSON.parse(replies.viewReply), selected:JSON.parse(replies.tableReply)});
  }
}
