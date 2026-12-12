const { invoke } = window.__TAURI_INTERNALS__;
const count = document.getElementById("count");
const process = document.getElementById("process");
const add = document.getElementById("add");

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
