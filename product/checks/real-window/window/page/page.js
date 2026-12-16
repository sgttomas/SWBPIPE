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

function track(field, receive) {
  const descriptor = Object.getOwnPropertyDescriptor(Object.getPrototypeOf(field), "value");
  let last = field.value;
  Object.defineProperty(field, "value", {
    get: descriptor.get,
    set(value) {
      descriptor.set.call(field, value);
      last = field.value;
    },
  });
  field.addEventListener("input", () => {
    if (field.value !== last) receive(field.value);
    last = field.value;
  });
}

track(member, display);
track(document.getElementById("note"), text => {
  document.body.setAttribute("aria-busy", "true");
  setTimeout(() => {
    document.getElementById("echo").textContent = text;
    document.body.removeAttribute("aria-busy");
  }, 90);
});
axis.addEventListener("change", display);
details.addEventListener("click", () => {
  details.setAttribute("aria-selected", "true");
  document.getElementById("detail").hidden = false;
});
document.getElementById("clear").addEventListener("click", () => {
  member.value = "";
  chosen.textContent = "Cleared";
  document.getElementById("notice").hidden = false;
  document.getElementById("more").hidden = false;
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
