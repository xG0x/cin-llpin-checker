# CIN / LLPIN Checker

A static, browser-only format checker for Indian **CIN** (Corporate Identification Number) and **LLPIN** (Limited Liability Partnership Identification Number).

All validation logic runs locally in **Rust compiled to WebAssembly (WASM)** with a plain **HTML, CSS, and JavaScript** frontend. No backend, database, API, or LLM is used.

> **Format check only. Does not confirm the company exists.**

---

## What It Does

- Validates **CIN** (21 characters):
  - `[1]` Listing status (`L` = Listed, `U` = Unlisted)
  - `[2-6]` Industry code (5 digits, NIC)
  - `[7-8]` State / RoC jurisdiction code (2 letters)
  - `[9-12]` Year of incorporation (`1850` through the current year passed from JS)
  - `[13-15]` Company type code (3 letters)
  - `[16-21]` Registration number (6 digits; `000000` rejected)
- Validates **LLPIN** (8 characters, `AAA-1234`):
  - `[1-3]` 3 letters
  - `[4]` Hyphen `-`
  - `[5-8]` 4 digits
  - Explicitly notes that **LLPIN does not encode state, year, or listing status**.
- Reports **all errors together** with exact 1-based positions and plain-English reasons.
- Flags unknown state/company type codes with an **Unrecognised code** warning instead of marking them invalid.
- Works on both phones (tested at `360px` width) and laptops, with **hover and tap** segment meanings.
- Includes a **"Try example"** button (`L17110MH1973PLC019786`).
- Shows separate messages for **empty**, **too long** (`> 64` chars), **non-ASCII**, and **wrong format** inputs.
- Trims leading/trailing spaces and accepts lowercase input.

---

## How Input Flows

```text
User input (HTML <input>, maxlength=120)
   │
   ▼
app.js calls validate_id(input, new Date().getFullYear())
   │
   ▼
Rust / WASM (src/lib.rs -> pkg/cin_llpin_checker_bg.wasm)
   - Trims whitespace
   - Checks empty / >64 chars / non-ASCII before slicing
   - Uppercases ASCII text
   - Validates length (21 = CIN, 8 = LLPIN, 7 = LLPIN missing hyphen, internal CIN spaces/hyphens)
   - Checks each segment in order (no regex crate)
   - Returns ValidationResult serialized as JSON via serde_json
   │
   ▼
app.js parses JSON and renders using textContent only (no innerHTML)
   │
   ▼
Status banner + interactive segment chips + decoded details + warnings + errors + disclaimer
```

---

## Code Table Sources & Limits

- **State codes (`lookup_state` in `src/lib.rs`):**
  - Standard Indian state/UT codes cross-checked against `ddvat.gov.in` (government source).
  - `PN` (Maharashtra, RoC Pune) and `TZ` (Tamil Nadu, RoC Coimbatore): **confirmed from real CIN examples**.
  - `OR` / `OD` (Odisha), `TG` / `TS` (Telangana), `UR` / `UT` (Uttarakhand): both variants appear in real CINs and return plain state names.
  - Excluded: `ME`, `MR`, `AD`, `BH`, `MI` (if entered, they trigger an `Unrecognised code` warning instead of failing).
- **Company type codes (`lookup_company_type` in `src/lib.rs`):**
  - `PLC`, `PTC`, `FTC`, `GOI`, `SGC`: widely documented across secondary CA/legal references.
  - `OPC`, `NPL`: **confirmed from real CIN examples**.
  - `ULL`, `ULT`, `FLC`, `GAP`, `GAT`: secondary sources (marked unverified in comments for easy double-check).
- **Limits:**
  - Format check only — does **not** verify with MCA whether the entity actually exists or is active.
  - No `mca.gov.in` master table was directly scraped; any unrecognised code produces a warning rather than a false rejection.

---

## Key Decisions

1. **No `regex` crate:** Simple length checks and byte-level ASCII checks keep the WASM binary tiny, fast, and easy to edit live.
2. **Non-ASCII guard before slicing:** `!trimmed.is_ascii()` runs before any `&s[a..b]` slice so multi-byte UTF-8 characters can never panic.
3. **Dynamic current year:** JavaScript passes `new Date().getFullYear()` into Rust so valid future-year CINs (e.g., 2027) work automatically without rebuilding WASM, while `cargo test` stays deterministic.
4. **`serde` + `serde_json`:** Clean, safe JSON serialization between Rust and JS with no manual string escaping.
5. **`textContent` only:** Prevents XSS when rendering user input and decoded strings.
6. **`pkg/` committed in git:** `pkg/.gitignore` (which `wasm-pack` creates containing `*`) is removed after every build so static hosts can deploy directly with zero build step.

---

## How to Run Locally

```powershell
# 1. Run Rust unit tests
cargo test

# 2. Rebuild WebAssembly package (only needed after editing src/lib.rs)
wasm-pack build --target web
Remove-Item -Path "pkg\.gitignore" -ErrorAction SilentlyContinue

# 3. Serve locally (ES modules + WASM require HTTP, not file://)
python -m http.server 8080 --bind 127.0.0.1
```

Then open `http://127.0.0.1:8080` in your browser.

---

## Deploy to GitHub Pages

1. Commit and push the repository (including `pkg/`):
   ```powershell
   git add .
   git commit -m "Complete CIN / LLPIN Checker"
   git branch -M main
   git remote add origin https://github.com/<your-username>/cin-llpin-checker.git
   git push -u origin main
   ```
2. On GitHub, open **Settings → Pages**.
3. Under **Build and deployment**, select **Deploy from a branch**.
4. Choose branch **`main`** and folder **`/ (root)`**, then click **Save**.
5. After ~1 minute, your site will be live at `https://<your-username>.github.io/cin-llpin-checker/`.
