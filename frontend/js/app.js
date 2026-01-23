import { bindForms } from "./ui.js";
import { loadMe } from "./data.js";
import { state } from "./state.js";
import { bootstrapData } from "./data.js";

const init = async () => {
  bindForms();
  await loadMe();
  if (state.user) {
    await bootstrapData();
  }
};

document.addEventListener("DOMContentLoaded", init);
