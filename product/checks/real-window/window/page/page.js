const { invoke } = window.__TAURI_INTERNALS__;
const count = document.getElementById("count");
const process = document.getElementById("process");
const add = document.getElementById("add");
const member = document.getElementById("name");
const axis = document.getElementById("axis");
const details = document.getElementById("details");
const chosen = document.getElementById("chosen");

function display() {
  chosen.textContent = `${member.value} (${axis.value})`;
}

member.addEventListener("input", display);
axis.addEventListener("change", display);
details.addEventListener("click", () => {
  details.setAttribute("aria-selected", "true");
  document.getElementById("detail").hidden = false;
});
document.getElementById("clear").addEventListener("click", () => {
  member.value = "";
  chosen.textContent = "Cleared";
});

let value = 0;

add.addEventListener("click", async () => {
  add.disabled = true;
  try {
    await invoke("save_count", { count: value + 1 });
    value += 1;
    count.textContent = String(value);
  } finally {
    add.disabled = false;
  }
});

value = await invoke("load_count");
count.textContent = String(value);
process.textContent = String(await invoke("process_id"));
document.body.dataset.ready = "true";
