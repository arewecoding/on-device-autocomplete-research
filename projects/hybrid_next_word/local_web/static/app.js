const editor = document.querySelector("#editor");
const suggestions = document.querySelector("#suggestions");
const suggestButton = document.querySelector("#suggestButton");
const modeSelect = document.querySelector("#modeSelect");
const lengthSelect = document.querySelector("#lengthSelect");
const latency = document.querySelector("#latency");
const modelStatus = document.querySelector("#modelStatus");

let currentCandidates = [];
let debounceTimer = null;
let requestNumber = 0;

function appendSuggestion(completion) {
  const value = editor.value;
  const punctuation = /^[.,!?;:]/.test(completion);
  const separator = value && !/\s$/.test(value) && !punctuation ? " " : "";
  editor.value = `${value}${separator}${completion}`;
  editor.focus();
  editor.setSelectionRange(editor.value.length, editor.value.length);
  requestSuggestions();
}

function renderCandidates(candidates) {
  currentCandidates = candidates;
  suggestions.replaceChildren();
  if (!candidates.length) {
    const empty = document.createElement("div");
    empty.className = "empty-state";
    empty.textContent = "No usable completion was found for this context.";
    suggestions.append(empty);
    return;
  }
  candidates.forEach((candidate, index) => {
    const button = document.createElement("button");
    button.type = "button";
    button.className = "suggestion";
    button.addEventListener("click", () => appendSuggestion(candidate.text));

    const number = document.createElement("span");
    number.className = "suggestion-index";
    number.textContent = String(index + 1).padStart(2, "0");

    const text = document.createElement("span");
    text.className = "suggestion-text";
    text.textContent = candidate.text;

    const tags = document.createElement("span");
    tags.className = "source-tags";
    candidate.sources.forEach((source) => {
      const tag = document.createElement("span");
      tag.className = "source-tag";
      tag.textContent = source;
      tags.append(tag);
    });
    button.append(number, text, tags);
    suggestions.append(button);
  });
}

async function requestSuggestions() {
  const myRequest = ++requestNumber;
  suggestButton.disabled = true;
  latency.textContent = "Thinking locally…";
  try {
    const response = await fetch("/api/suggest", {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({
        text: editor.value,
        mode: modeSelect.value,
        max_words: Number(lengthSelect.value),
      }),
    });
    const result = await response.json();
    if (!response.ok) throw new Error(result.error || "Prediction failed");
    if (myRequest !== requestNumber) return;
    renderCandidates(result.candidates);
    latency.textContent = `${result.latency_ms.toFixed(0)} ms · ${result.mode}`;
  } catch (error) {
    if (myRequest !== requestNumber) return;
    currentCandidates = [];
    suggestions.innerHTML = `<div class="empty-state"></div>`;
    suggestions.firstElementChild.textContent = error.message;
    latency.textContent = "Model unavailable";
  } finally {
    if (myRequest === requestNumber) suggestButton.disabled = false;
  }
}

function scheduleSuggestion() {
  window.clearTimeout(debounceTimer);
  debounceTimer = window.setTimeout(requestSuggestions, 550);
}

editor.addEventListener("input", scheduleSuggestion);
editor.addEventListener("keydown", (event) => {
  if (event.key === "Tab" && currentCandidates.length) {
    event.preventDefault();
    appendSuggestion(currentCandidates[0].text);
  }
});
suggestButton.addEventListener("click", requestSuggestions);
modeSelect.addEventListener("change", requestSuggestions);
lengthSelect.addEventListener("change", requestSuggestions);

async function initialize() {
  try {
    const response = await fetch("/api/health");
    const health = await response.json();
    const millions = (health.model.parameters / 1_000_000).toFixed(1);
    modelStatus.classList.add("ready");
    modelStatus.lastChild.textContent = ` Ready · ${millions}M · ${health.model.device}`;
    requestSuggestions();
  } catch {
    modelStatus.lastChild.textContent = " Model unavailable";
  }
}

initialize();
