import init, { validate_id } from "./pkg/cin_llpin_checker.js";

const EXAMPLE_CIN = "L17110MH1973PLC019786";

const form = document.getElementById("check-form");
const inputEl = document.getElementById("id-input");
const exampleBtn = document.getElementById("example-btn");
const clearBtn = document.getElementById("clear-btn");
const charCountEl = document.getElementById("char-count");
const wasmStatusEl = document.getElementById("wasm-status");

const resultSection = document.getElementById("result-section");
const statusBanner = document.getElementById("status-banner");
const categoryMsg = document.getElementById("category-msg");
const segmentsWrapper = document.getElementById("segments-wrapper");
const segmentsGrid = document.getElementById("segments-grid");
const segmentDetail = document.getElementById("segment-detail");
const decodedWrapper = document.getElementById("decoded-wrapper");
const decodedGrid = document.getElementById("decoded-grid");
const llpinNote = document.getElementById("llpin-note");
const warningsWrapper = document.getElementById("warnings-wrapper");
const warningsList = document.getElementById("warnings-list");
const errorsWrapper = document.getElementById("errors-wrapper");
const errorsList = document.getElementById("errors-list");
const disclaimerEl = document.getElementById("disclaimer");

let wasmReady = false;

function updateCharCount() {
  const count = inputEl.value.trim().length;
  charCountEl.textContent = count === 1 ? "1 char" : `${count} chars`;
}

function clearElement(el) {
  while (el.firstChild) {
    el.removeChild(el.firstChild);
  }
}

function addDecodedItem(label, value) {
  const wrap = document.createElement("div");
  wrap.className = "decoded-item";

  const dt = document.createElement("dt");
  dt.textContent = label;

  const dd = document.createElement("dd");
  dd.textContent = value;

  wrap.appendChild(dt);
  wrap.appendChild(dd);
  decodedGrid.appendChild(wrap);
}

function showSegmentDetail(seg, buttonEl) {
  const allButtons = segmentsGrid.querySelectorAll(".segment-chip");
  allButtons.forEach((btn) => btn.classList.remove("seg-active"));
  buttonEl.classList.add("seg-active");

  segmentDetail.textContent = `Position ${seg.position} (${seg.label}): "${seg.value}" — ${seg.meaning}`;
  segmentDetail.classList.remove("hidden");
}

function renderResult(res) {
  resultSection.classList.remove("hidden");

  // 1. Status banner
  statusBanner.className = "banner";
  if (res.valid && res.warnings.length > 0) {
    statusBanner.classList.add("banner-warn");
    statusBanner.textContent = `Valid ${res.kind} format (with ${res.warnings.length} unrecognised code warning${res.warnings.length > 1 ? "s" : ""})`;
  } else if (res.valid) {
    statusBanner.classList.add("banner-ok");
    statusBanner.textContent = `Valid ${res.kind} format`;
  } else if (res.error_category === "EMPTY") {
    statusBanner.classList.add("banner-err");
    statusBanner.textContent = "Empty input";
  } else if (res.error_category === "TOO_LONG") {
    statusBanner.classList.add("banner-err");
    statusBanner.textContent = "Input is too long";
  } else if (res.error_category === "NON_ASCII") {
    statusBanner.classList.add("banner-err");
    statusBanner.textContent = "Invalid characters (non-ASCII)";
  } else {
    statusBanner.classList.add("banner-err");
    statusBanner.textContent = res.kind === "UNKNOWN"
      ? "Invalid CIN / LLPIN format"
      : `Invalid ${res.kind} format`;
  }

  // 2. Separate category-specific message
  const hasSegments = Boolean(
    res.decoded && Array.isArray(res.decoded.segments) && res.decoded.segments.length > 0
  );
  if (res.error_category === "EMPTY") {
    categoryMsg.textContent = "Nothing was entered. Paste a 21-character CIN or an LLPIN like AAA-1234, or click \"Try example\".";
    categoryMsg.classList.remove("hidden");
  } else if (res.error_category === "TOO_LONG") {
    categoryMsg.textContent = "Your input is longer than 64 characters. Please paste only the CIN (21 chars) or LLPIN (8 chars).";
    categoryMsg.classList.remove("hidden");
  } else if (res.error_category === "NON_ASCII") {
    categoryMsg.textContent = "Only English letters (A-Z), digits (0-9), and hyphen (-) are allowed.";
    categoryMsg.classList.remove("hidden");
  } else if (!res.valid) {
    const noun = res.errors.length === 1 ? "issue" : "issues";
    const tail = hasSegments
      ? "Check the highlighted positions below."
      : "See the details below.";
    categoryMsg.textContent = `Found ${res.errors.length} ${noun}. ${tail}`;
    categoryMsg.classList.remove("hidden");
  } else {
    categoryMsg.classList.add("hidden");
  }

  // 3. Interactive segment chips (hover AND tap)
  clearElement(segmentsGrid);
  segmentDetail.classList.add("hidden");
  if (hasSegments) {
    segmentsWrapper.classList.remove("hidden");
    let defaultPick = null;
    res.decoded.segments.forEach((seg, index) => {
      const btn = document.createElement("button");
      btn.type = "button";
      btn.className = `segment-chip seg-${seg.status}`;
      btn.setAttribute("aria-label", `Position ${seg.position} ${seg.label}: ${seg.meaning}`);
      btn.title = `${seg.label} (${seg.position}): ${seg.meaning}`;

      const valSpan = document.createElement("span");
      valSpan.className = "seg-val";
      valSpan.textContent = seg.value;

      const posSpan = document.createElement("span");
      posSpan.className = "seg-pos";
      posSpan.textContent = `[${seg.position}]`;

      btn.appendChild(valSpan);
      btn.appendChild(posSpan);

      // Works on hover, keyboard focus, AND tap/click on mobile
      btn.addEventListener("mouseenter", () => showSegmentDetail(seg, btn));
      btn.addEventListener("focus", () => showSegmentDetail(seg, btn));
      btn.addEventListener("click", () => showSegmentDetail(seg, btn));

      segmentsGrid.appendChild(btn);

      if (index === 0 || (seg.status === "error" && (!defaultPick || defaultPick.seg.status !== "error"))) {
        defaultPick = { seg, btn };
      }
    });
    if (defaultPick) {
      showSegmentDetail(defaultPick.seg, defaultPick.btn);
    }
  } else {
    segmentsWrapper.classList.add("hidden");
  }

  // 4. All six decoded fields clearly
  clearElement(decodedGrid);
  if (res.decoded) {
    decodedWrapper.classList.remove("hidden");
    const d = res.decoded;
    const isLLP = d.entity_type === "LLP";

    addDecodedItem("Status", res.valid ? (res.warnings.length ? "Valid (with warning)" : "Valid") : "Invalid");
    addDecodedItem("Entity Type", d.entity_type);
    addDecodedItem("Listing Status", isLLP ? "Not encoded in LLPIN" : (d.listing_status || "Invalid"));
    addDecodedItem(
      "State",
      isLLP
        ? "Not encoded in LLPIN"
        : d.state_name
          ? `${d.state_name} (${d.state_code})`
          : `Unrecognised / invalid (${d.state_code})`
    );
    addDecodedItem("Year of Incorporation", isLLP ? "Not encoded in LLPIN" : (d.year || "Invalid"));
    addDecodedItem(
      "Company Type",
      isLLP
        ? "Not encoded in LLPIN"
        : d.company_type_name
          ? `${d.company_type_name} (${d.company_type_code})`
          : `Unrecognised / invalid (${d.company_type_code})`
    );

    if (d.industry_code) {
      addDecodedItem("Industry Code (NIC)", d.industry_code);
    }
    if (d.registration_number) {
      addDecodedItem("Registration Number", d.registration_number);
    }

    if (d.note) {
      llpinNote.textContent = d.note;
      llpinNote.classList.remove("hidden");
    } else {
      llpinNote.classList.add("hidden");
    }
  } else {
    decodedWrapper.classList.add("hidden");
    llpinNote.classList.add("hidden");
  }

  // 5. Warnings (Unrecognised code)
  clearElement(warningsList);
  if (res.warnings.length > 0) {
    warningsWrapper.classList.remove("hidden");
    res.warnings.forEach((w) => {
      const li = document.createElement("li");
      li.textContent = `[${w.position}] ${w.segment}: ${w.message}`;
      warningsList.appendChild(li);
    });
  } else {
    warningsWrapper.classList.add("hidden");
  }

  // 6. All errors together
  clearElement(errorsList);
  if (res.errors.length > 0) {
    errorsWrapper.classList.remove("hidden");
    res.errors.forEach((e) => {
      const li = document.createElement("li");
      li.textContent = `[${e.position}] ${e.segment}: ${e.reason}`;
      errorsList.appendChild(li);
    });
  } else {
    errorsWrapper.classList.add("hidden");
  }

  // 7. Always show format-check disclaimer
  disclaimerEl.textContent = res.disclaimer;
}

function runCheck() {
  if (!wasmReady) {
    return;
  }
  const currentYear = new Date().getFullYear();
  const jsonText = validate_id(inputEl.value, currentYear);
  const parsed = JSON.parse(jsonText);
  renderResult(parsed);
}

form.addEventListener("submit", (event) => {
  event.preventDefault();
  runCheck();
});

inputEl.addEventListener("input", () => {
  updateCharCount();
});

exampleBtn.addEventListener("click", () => {
  inputEl.value = EXAMPLE_CIN;
  updateCharCount();
  runCheck();
});

clearBtn.addEventListener("click", () => {
  inputEl.value = "";
  updateCharCount();
  resultSection.classList.add("hidden");
  inputEl.focus();
});

async function main() {
  try {
    await init();
    wasmReady = true;
    wasmStatusEl.textContent = "Ready (running locally in WebAssembly).";
    updateCharCount();
  } catch (err) {
    wasmStatusEl.textContent = "Failed to load WebAssembly: " + err.message;
  }
}

main();
