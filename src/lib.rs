use serde::Serialize;
use wasm_bindgen::prelude::*;

/// Maximum raw input length we accept before rejecting as "very long".
/// CIN is 21 chars and LLPIN is 8 chars; 64 gives room for stray spaces/text.
const MAX_INPUT_LEN: usize = 64;

/// Minimum year allowed for CIN incorporation year (positions 9-12).
/// Maximum year is passed in from JavaScript (`new Date().getFullYear()`)
/// so the validator stays accurate in future years without rebuilding WASM.
const MIN_YEAR: u32 = 1850;

/// Standard disclaimer required on every result.
const DISCLAIMER: &str = "Format check only. Does not confirm the company exists.";

/// One validation error pointing to the exact 1-based position and why it failed.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct ValidationError {
    pub position: String, // e.g. "1", "2-6", "7-8", "all"
    pub segment: String,  // e.g. "Listing Status"
    pub value: String,    // what the user typed in that position
    pub reason: String,   // plain-English reason
}

/// Non-fatal warning (used for unrecognised state or company type codes).
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct ValidationWarning {
    pub position: String,
    pub segment: String,
    pub code: String,
    pub message: String,
}

/// One visual segment for hover/tap explanations in the UI.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct SegmentInfo {
    pub position: String,
    pub label: String,
    pub value: String,
    pub meaning: String,
    pub status: String, // "ok" | "warning" | "error"
}

/// Decoded details extracted from a valid (or partially checkable) CIN/LLPIN.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct DecodedInfo {
    pub entity_type: String,                 // "Company" or "LLP"
    pub listing_status: Option<String>,      // "Listed" / "Unlisted" (CIN only)
    pub industry_code: Option<String>,       // 5 digits (CIN only)
    pub state_code: Option<String>,          // 2 letters (CIN only)
    pub state_name: Option<String>,          // Plain-English name, None if unrecognised
    pub year: Option<String>,                // 4 digits (CIN only)
    pub company_type_code: Option<String>,   // 3 letters (CIN only)
    pub company_type_name: Option<String>,   // Plain-English name, None if unrecognised
    pub registration_number: Option<String>, // 6 digits (CIN only)
    pub note: Option<String>,                // Extra note (e.g. LLPIN lacks state/year/listing)
    pub segments: Vec<SegmentInfo>,
}

/// Single structured result returned from Rust (serialized to JSON for JavaScript).
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct ValidationResult {
    pub valid: bool,
    pub input: String,
    pub kind: String, // "CIN" | "LLPIN" | "EMPTY" | "TOO_LONG" | "UNKNOWN"
    pub error_category: Option<String>, // None | "EMPTY" | "TOO_LONG" | "NON_ASCII" | "FORMAT"
    pub errors: Vec<ValidationError>,
    pub warnings: Vec<ValidationWarning>,
    pub decoded: Option<DecodedInfo>,
    pub disclaimer: String,
}

/// Look up a 2-letter CIN state / RoC jurisdiction code.
/// Source notes:
/// - Standard codes from ddvat.gov.in (gov site).
/// - PN (Maharashtra, RoC Pune) and TZ (Tamil Nadu, RoC Coimbatore): confirmed from real CINs.
/// - OR/OD (Odisha), TG/TS (Telangana), UR/UT (Uttarakhand): both variants appear in real CINs.
/// - Excluded: ME, MR, AD, BH, MI (unknown codes trigger an "Unrecognised code" warning).
fn lookup_state(code: &str) -> Option<&'static str> {
    match code {
        "AN" => Some("Andaman and Nicobar Islands"),
        "AP" => Some("Andhra Pradesh"),
        "AR" => Some("Arunachal Pradesh"),
        "AS" => Some("Assam"),
        "BR" => Some("Bihar"),
        "CH" => Some("Chandigarh"),
        "CT" => Some("Chhattisgarh"),
        "DD" => Some("Daman and Diu"),
        "DL" => Some("Delhi"),
        "DN" => Some("Dadra and Nagar Haveli"),
        "GA" => Some("Goa"),
        "GJ" => Some("Gujarat"),
        "HP" => Some("Himachal Pradesh"),
        "HR" => Some("Haryana"),
        "JH" => Some("Jharkhand"),
        "JK" => Some("Jammu and Kashmir"),
        "KA" => Some("Karnataka"),
        "KL" => Some("Kerala"),
        "LD" => Some("Lakshadweep"),
        "MH" => Some("Maharashtra"),
        "ML" => Some("Meghalaya"),
        "MN" => Some("Manipur"),
        "MP" => Some("Madhya Pradesh"),
        "MZ" => Some("Mizoram"),
        "NL" => Some("Nagaland"),
        "OD" => Some("Odisha"),
        "OR" => Some("Odisha"),
        "PB" => Some("Punjab"),
        "PN" => Some("Maharashtra (RoC Pune)"), // Confirmed from real CINs
        "PY" => Some("Puducherry"),
        "RJ" => Some("Rajasthan"),
        "SK" => Some("Sikkim"),
        "TG" => Some("Telangana"),
        "TN" => Some("Tamil Nadu"),
        "TR" => Some("Tripura"),
        "TS" => Some("Telangana"),
        "TZ" => Some("Tamil Nadu (RoC Coimbatore)"), // Confirmed from real CINs
        "UP" => Some("Uttar Pradesh"),
        "UR" => Some("Uttarakhand"),
        "UT" => Some("Uttarakhand"),
        "WB" => Some("West Bengal"),
        _ => None,
    }
}

/// Look up a 3-letter CIN company type code (positions 13-15).
/// Source notes:
/// - PLC, PTC, FTC, GOI, SGC: widely documented (secondary sources).
/// - OPC, NPL: confirmed from real CIN examples.
/// - ULL, ULT, FLC, GAP, GAT: secondary sources (marked unverified for double-check).
fn lookup_company_type(code: &str) -> Option<&'static str> {
    match code {
        "PLC" => Some("Public Limited Company"),
        "PTC" => Some("Private Limited Company"),
        "FTC" => Some("Subsidiary of a Foreign Company"),
        "GOI" => Some("Government of India Company"),
        "SGC" => Some("State Government Company"),
        "OPC" => Some("One Person Company"),                 // Confirmed from examples
        "NPL" => Some("Not-for-Profit / Section 8 Company"), // Confirmed from examples
        "ULL" => Some("Public Company with Unlimited Liability"), // Unverified (secondary source)
        "ULT" => Some("Private Company with Unlimited Liability"), // Unverified (secondary source)
        "FLC" => Some("Financial Leasing Company"),          // Unverified (secondary source)
        "GAP" => Some("General Association - Public"),       // Unverified (secondary source)
        "GAT" => Some("General Association - Private"),      // Unverified (secondary source)
        _ => None,
    }
}

/// Main Rust validation function (no regex crate).
/// Step 1: Trim spaces and check empty / very long / non-ASCII safely.
/// Step 2: Uppercase ASCII text so lowercase input works seamlessly.
/// Step 3: Route by length (21 -> CIN, 8 -> LLPIN).
pub fn validate_id_core(raw_input: &str, max_year: u32) -> ValidationResult {
    let trimmed = raw_input.trim();

    if trimmed.is_empty() {
        return ValidationResult {
            valid: false,
            input: String::new(),
            kind: "EMPTY".to_string(),
            error_category: Some("EMPTY".to_string()),
            errors: vec![ValidationError {
                position: "all".to_string(),
                segment: "Input".to_string(),
                value: String::new(),
                reason: "Please enter a CIN (21 characters) or LLPIN (like AAA-1234).".to_string(),
            }],
            warnings: Vec::new(),
            decoded: None,
            disclaimer: DISCLAIMER.to_string(),
        };
    }

    // Count characters (safe even for multi-byte UTF-8 input).
    let char_count = trimmed.chars().count();
    if char_count > MAX_INPUT_LEN {
        return ValidationResult {
            valid: false,
            input: trimmed.chars().take(MAX_INPUT_LEN).collect(),
            kind: "TOO_LONG".to_string(),
            error_category: Some("TOO_LONG".to_string()),
            errors: vec![ValidationError {
                position: "all".to_string(),
                segment: "Length".to_string(),
                value: format!("{} characters", char_count),
                reason: format!(
                    "Input is too long ({} characters). A CIN is 21 characters and an LLPIN is 8 characters.",
                    char_count
                ),
            }],
            warnings: Vec::new(),
            decoded: None,
            disclaimer: DISCLAIMER.to_string(),
        };
    }

    // Reject non-ASCII BEFORE any byte slicing (&s[start..end]) so we can never panic.
    if !trimmed.is_ascii() {
        let mut errors = Vec::new();
        for (idx, ch) in trimmed.chars().enumerate() {
            if !ch.is_ascii() {
                errors.push(ValidationError {
                    position: format!("{}", idx + 1),
                    segment: "Character".to_string(),
                    value: ch.to_string(),
                    reason: format!(
                        "Position {} contains a non-ASCII character '{}'. Only English letters (A-Z), digits (0-9), and hyphen (-) are allowed.",
                        idx + 1,
                        ch
                    ),
                });
            }
        }
        return ValidationResult {
            valid: false,
            input: trimmed.to_string(),
            kind: "UNKNOWN".to_string(),
            error_category: Some("NON_ASCII".to_string()),
            errors,
            warnings: Vec::new(),
            decoded: None,
            disclaimer: DISCLAIMER.to_string(),
        };
    }

    // Safe to uppercase and slice by byte index from here because `trimmed` is pure ASCII.
    let clean = trimmed.to_ascii_uppercase();

    match clean.len() {
        21 => validate_cin(&clean, max_year),
        8 => validate_llpin(&clean),
        7 if is_all_ascii_letters(&clean[0..3]) && is_all_ascii_digits(&clean[3..7]) => {
            ValidationResult {
                valid: false,
                input: clean.clone(),
                kind: "LLPIN".to_string(),
                error_category: Some("FORMAT".to_string()),
                errors: vec![ValidationError {
                    position: "4".to_string(),
                    segment: "Separator".to_string(),
                    value: "(missing)".to_string(),
                    reason: "Missing hyphen '-' at position 4. LLPIN format is AAA-1234."
                        .to_string(),
                }],
                warnings: Vec::new(),
                decoded: Some(DecodedInfo {
                    entity_type: "LLP".to_string(),
                    listing_status: None,
                    industry_code: None,
                    state_code: None,
                    state_name: None,
                    year: None,
                    company_type_code: None,
                    company_type_name: None,
                    registration_number: None,
                    note: Some(
                        "LLPIN does not encode state, year of incorporation, or listing status."
                            .to_string(),
                    ),
                    segments: vec![
                        SegmentInfo {
                            position: "1-3".to_string(),
                            label: "Prefix".to_string(),
                            value: clean[0..3].to_string(),
                            meaning: "3-letter LLPIN prefix".to_string(),
                            status: "ok".to_string(),
                        },
                        SegmentInfo {
                            position: "4".to_string(),
                            label: "Separator".to_string(),
                            value: "-".to_string(),
                            meaning: "Invalid: missing required hyphen '-'".to_string(),
                            status: "error".to_string(),
                        },
                        SegmentInfo {
                            position: "5-8".to_string(),
                            label: "Number".to_string(),
                            value: clean[3..7].to_string(),
                            meaning: "4-digit LLPIN serial number".to_string(),
                            status: "ok".to_string(),
                        },
                    ],
                }),
                disclaimer: DISCLAIMER.to_string(),
            }
        }
        len => {
            let stripped: String = clean
                .chars()
                .filter(|c| *c != ' ' && *c != '-' && *c != '\t')
                .collect();
            if stripped.len() == 21 && (clean.contains(' ') || clean.contains('-') || clean.contains('\t')) {
                ValidationResult {
                    valid: false,
                    input: clean.clone(),
                    kind: "CIN".to_string(),
                    error_category: Some("FORMAT".to_string()),
                    errors: vec![ValidationError {
                        position: "all".to_string(),
                        segment: "Separators".to_string(),
                        value: clean,
                        reason: "CIN must not contain spaces or hyphens. Enter the 21 characters together."
                            .to_string(),
                    }],
                    warnings: Vec::new(),
                    decoded: None,
                    disclaimer: DISCLAIMER.to_string(),
                }
            } else {
                let reason = if (17..=20).contains(&len) {
                    let missing = 21 - len;
                    let noun = if missing == 1 { "character" } else { "characters" };
                    format!(
                        "Expected 21 characters for a CIN ({} {} missing), got {}. (LLPIN is 8 characters like AAA-1234.)",
                        missing, noun, len
                    )
                } else if (22..=25).contains(&len) {
                    let extra = len - 21;
                    let noun = if extra == 1 { "character" } else { "characters" };
                    format!(
                        "Expected 21 characters for a CIN ({} extra {}), got {}. (LLPIN is 8 characters like AAA-1234.)",
                        extra, noun, len
                    )
                } else {
                    format!(
                        "Expected 21 characters for a CIN or 8 characters for an LLPIN (AAA-1234), but got {}.",
                        len
                    )
                };
                ValidationResult {
                    valid: false,
                    input: clean,
                    kind: "UNKNOWN".to_string(),
                    error_category: Some("FORMAT".to_string()),
                    errors: vec![ValidationError {
                        position: "all".to_string(),
                        segment: "Length".to_string(),
                        value: format!("{} characters", len),
                        reason,
                    }],
                    warnings: Vec::new(),
                    decoded: None,
                    disclaimer: DISCLAIMER.to_string(),
                }
            }
        }
    }
}

/// Validate a 21-character ASCII uppercase CIN segment by segment:
/// [1]     Listing status: L or U
/// [2-6]   Industry code: 5 digits
/// [7-8]   State code: 2 letters (unknown code => warning, NOT invalid)
/// [9-12]  Year: 4 digits (must be MIN_YEAR..=max_year)
/// [13-15] Company type: 3 letters (unknown code => warning, NOT invalid)
/// [16-21] Registration number: 6 digits
fn validate_cin(s: &str, max_year: u32) -> ValidationResult {
    let mut errors = Vec::new();
    let mut warnings = Vec::new();
    let mut segments = Vec::new();

    let listing = &s[0..1];
    let industry = &s[1..6];
    let state = &s[6..8];
    let year = &s[8..12];
    let comp_type = &s[12..15];
    let reg_no = &s[15..21];

    // 1. Listing Status [1]
    let listing_meaning = match listing {
        "L" => {
            segments.push(SegmentInfo {
                position: "1".to_string(),
                label: "Listing Status".to_string(),
                value: listing.to_string(),
                meaning: "Listed company".to_string(),
                status: "ok".to_string(),
            });
            Some("Listed".to_string())
        }
        "U" => {
            segments.push(SegmentInfo {
                position: "1".to_string(),
                label: "Listing Status".to_string(),
                value: listing.to_string(),
                meaning: "Unlisted company".to_string(),
                status: "ok".to_string(),
            });
            Some("Unlisted".to_string())
        }
        _ => {
            errors.push(ValidationError {
                position: "1".to_string(),
                segment: "Listing Status".to_string(),
                value: listing.to_string(),
                reason: format!("Position 1 must be 'L' (Listed) or 'U' (Unlisted), got '{}'.", listing),
            });
            segments.push(SegmentInfo {
                position: "1".to_string(),
                label: "Listing Status".to_string(),
                value: listing.to_string(),
                meaning: "Invalid: must be L or U".to_string(),
                status: "error".to_string(),
            });
            None
        }
    };

    // 2. Industry Code [2-6]
    if is_all_ascii_digits(industry) {
        segments.push(SegmentInfo {
            position: "2-6".to_string(),
            label: "Industry Code".to_string(),
            value: industry.to_string(),
            meaning: "5-digit NIC industry code".to_string(),
            status: "ok".to_string(),
        });
    } else {
        let bad_pos = find_non_digit_positions(industry, 2);
        errors.push(ValidationError {
            position: "2-6".to_string(),
            segment: "Industry Code".to_string(),
            value: industry.to_string(),
            reason: format!(
                "Positions 2-6 must be 5 digits (0-9). Non-digit at position(s): {}.",
                bad_pos
            ),
        });
        segments.push(SegmentInfo {
            position: "2-6".to_string(),
            label: "Industry Code".to_string(),
            value: industry.to_string(),
            meaning: "Invalid: must be 5 digits".to_string(),
            status: "error".to_string(),
        });
    }

    // 3. State Code [7-8]
    let state_name = if is_all_ascii_letters(state) {
        if let Some(name) = lookup_state(state) {
            segments.push(SegmentInfo {
                position: "7-8".to_string(),
                label: "State Code".to_string(),
                value: state.to_string(),
                meaning: name.to_string(),
                status: "ok".to_string(),
            });
            Some(name.to_string())
        } else {
            warnings.push(ValidationWarning {
                position: "7-8".to_string(),
                segment: "State Code".to_string(),
                code: state.to_string(),
                message: format!("Unrecognised code '{}' at positions 7-8 (state code).", state),
            });
            segments.push(SegmentInfo {
                position: "7-8".to_string(),
                label: "State Code".to_string(),
                value: state.to_string(),
                meaning: "Unrecognised code".to_string(),
                status: "warning".to_string(),
            });
            None
        }
    } else {
        let bad_pos = find_non_letter_positions(state, 7);
        errors.push(ValidationError {
            position: "7-8".to_string(),
            segment: "State Code".to_string(),
            value: state.to_string(),
            reason: format!(
                "Positions 7-8 must be 2 letters (A-Z). Non-letter at position(s): {}.",
                bad_pos
            ),
        });
        segments.push(SegmentInfo {
            position: "7-8".to_string(),
            label: "State Code".to_string(),
            value: state.to_string(),
            meaning: "Invalid: must be 2 letters".to_string(),
            status: "error".to_string(),
        });
        None
    };

    // 4. Incorporation Year [9-12]
    let valid_year = if is_all_ascii_digits(year) {
        let y: u32 = year.parse().unwrap_or(0);
        if y == 0 {
            errors.push(ValidationError {
                position: "9-12".to_string(),
                segment: "Year".to_string(),
                value: year.to_string(),
                reason: "Positions 9-12 cannot be '0000'.".to_string(),
            });
            segments.push(SegmentInfo {
                position: "9-12".to_string(),
                label: "Year".to_string(),
                value: year.to_string(),
                meaning: "Invalid: year cannot be 0000".to_string(),
                status: "error".to_string(),
            });
            false
        } else if y < MIN_YEAR {
            errors.push(ValidationError {
                position: "9-12".to_string(),
                segment: "Year".to_string(),
                value: year.to_string(),
                reason: format!(
                    "Positions 9-12 year {} is earlier than {} (minimum supported year).",
                    y, MIN_YEAR
                ),
            });
            segments.push(SegmentInfo {
                position: "9-12".to_string(),
                label: "Year".to_string(),
                value: year.to_string(),
                meaning: format!("Invalid: year must be between {} and {}", MIN_YEAR, max_year),
                status: "error".to_string(),
            });
            false
        } else if y > max_year {
            errors.push(ValidationError {
                position: "9-12".to_string(),
                segment: "Year".to_string(),
                value: year.to_string(),
                reason: format!(
                    "Positions 9-12 year {} is in the future (maximum allowed is {}).",
                    y, max_year
                ),
            });
            segments.push(SegmentInfo {
                position: "9-12".to_string(),
                label: "Year".to_string(),
                value: year.to_string(),
                meaning: format!("Invalid: year cannot be in the future (max {})", max_year),
                status: "error".to_string(),
            });
            false
        } else {
            segments.push(SegmentInfo {
                position: "9-12".to_string(),
                label: "Year".to_string(),
                value: year.to_string(),
                meaning: format!("Year of incorporation: {}", year),
                status: "ok".to_string(),
            });
            true
        }
    } else {
        let bad_pos = find_non_digit_positions(year, 9);
        errors.push(ValidationError {
            position: "9-12".to_string(),
            segment: "Year".to_string(),
            value: year.to_string(),
            reason: format!(
                "Positions 9-12 must be a 4-digit year (0-9). Non-digit at position(s): {}.",
                bad_pos
            ),
        });
        segments.push(SegmentInfo {
            position: "9-12".to_string(),
            label: "Year".to_string(),
            value: year.to_string(),
            meaning: "Invalid: must be 4 digits".to_string(),
            status: "error".to_string(),
        });
        false
    };
    let _ = valid_year;

    // 5. Company Type Code [13-15]
    let comp_type_name = if is_all_ascii_letters(comp_type) {
        if let Some(name) = lookup_company_type(comp_type) {
            segments.push(SegmentInfo {
                position: "13-15".to_string(),
                label: "Company Type".to_string(),
                value: comp_type.to_string(),
                meaning: name.to_string(),
                status: "ok".to_string(),
            });
            Some(name.to_string())
        } else {
            warnings.push(ValidationWarning {
                position: "13-15".to_string(),
                segment: "Company Type".to_string(),
                code: comp_type.to_string(),
                message: format!(
                    "Unrecognised code '{}' at positions 13-15 (company type code).",
                    comp_type
                ),
            });
            segments.push(SegmentInfo {
                position: "13-15".to_string(),
                label: "Company Type".to_string(),
                value: comp_type.to_string(),
                meaning: "Unrecognised code".to_string(),
                status: "warning".to_string(),
            });
            None
        }
    } else {
        let bad_pos = find_non_letter_positions(comp_type, 13);
        errors.push(ValidationError {
            position: "13-15".to_string(),
            segment: "Company Type".to_string(),
            value: comp_type.to_string(),
            reason: format!(
                "Positions 13-15 must be 3 letters (A-Z). Non-letter at position(s): {}.",
                bad_pos
            ),
        });
        segments.push(SegmentInfo {
            position: "13-15".to_string(),
            label: "Company Type".to_string(),
            value: comp_type.to_string(),
            meaning: "Invalid: must be 3 letters".to_string(),
            status: "error".to_string(),
        });
        None
    };

    // 6. Registration Number [16-21]
    if !is_all_ascii_digits(reg_no) {
        let bad_pos = find_non_digit_positions(reg_no, 16);
        errors.push(ValidationError {
            position: "16-21".to_string(),
            segment: "Registration Number".to_string(),
            value: reg_no.to_string(),
            reason: format!(
                "Positions 16-21 must be 6 digits (0-9). Non-digit at position(s): {}.",
                bad_pos
            ),
        });
        segments.push(SegmentInfo {
            position: "16-21".to_string(),
            label: "Registration Number".to_string(),
            value: reg_no.to_string(),
            meaning: "Invalid: must be 6 digits".to_string(),
            status: "error".to_string(),
        });
    } else if reg_no == "000000" {
        errors.push(ValidationError {
            position: "16-21".to_string(),
            segment: "Registration Number".to_string(),
            value: reg_no.to_string(),
            reason: "Positions 16-21 cannot be all zeros (000000).".to_string(),
        });
        segments.push(SegmentInfo {
            position: "16-21".to_string(),
            label: "Registration Number".to_string(),
            value: reg_no.to_string(),
            meaning: "Invalid: cannot be all zeros".to_string(),
            status: "error".to_string(),
        });
    } else {
        segments.push(SegmentInfo {
            position: "16-21".to_string(),
            label: "Registration Number".to_string(),
            value: reg_no.to_string(),
            meaning: "6-digit RoC registration number".to_string(),
            status: "ok".to_string(),
        });
    }

    let valid = errors.is_empty();
    let error_category = if valid { None } else { Some("FORMAT".to_string()) };

    ValidationResult {
        valid,
        input: s.to_string(),
        kind: "CIN".to_string(),
        error_category,
        errors,
        warnings,
        decoded: Some(DecodedInfo {
            entity_type: "Company".to_string(),
            listing_status: listing_meaning,
            industry_code: Some(industry.to_string()),
            state_code: Some(state.to_string()),
            state_name,
            year: Some(year.to_string()),
            company_type_code: Some(comp_type.to_string()),
            company_type_name: comp_type_name,
            registration_number: Some(reg_no.to_string()),
            note: None,
            segments,
        }),
        disclaimer: DISCLAIMER.to_string(),
    }
}

/// Validate an 8-character ASCII uppercase LLPIN: AAA-1234
/// [1-3] 3 letters (A-Z)
/// [4]   hyphen '-'
/// [5-8] 4 digits (0-9)
fn validate_llpin(s: &str) -> ValidationResult {
    let mut errors = Vec::new();
    let mut segments = Vec::new();

    let prefix = &s[0..3];
    let hyphen = &s[3..4];
    let digits = &s[4..8];

    // 1. Letters [1-3]
    if is_all_ascii_letters(prefix) {
        segments.push(SegmentInfo {
            position: "1-3".to_string(),
            label: "Prefix".to_string(),
            value: prefix.to_string(),
            meaning: "3-letter LLPIN prefix".to_string(),
            status: "ok".to_string(),
        });
    } else {
        let bad_pos = find_non_letter_positions(prefix, 1);
        errors.push(ValidationError {
            position: "1-3".to_string(),
            segment: "Prefix".to_string(),
            value: prefix.to_string(),
            reason: format!(
                "Positions 1-3 must be 3 letters (A-Z). Non-letter at position(s): {}.",
                bad_pos
            ),
        });
        segments.push(SegmentInfo {
            position: "1-3".to_string(),
            label: "Prefix".to_string(),
            value: prefix.to_string(),
            meaning: "Invalid: must be 3 letters".to_string(),
            status: "error".to_string(),
        });
    }

    // 2. Hyphen [4]
    if hyphen == "-" {
        segments.push(SegmentInfo {
            position: "4".to_string(),
            label: "Separator".to_string(),
            value: hyphen.to_string(),
            meaning: "Required hyphen separator".to_string(),
            status: "ok".to_string(),
        });
    } else {
        errors.push(ValidationError {
            position: "4".to_string(),
            segment: "Separator".to_string(),
            value: hyphen.to_string(),
            reason: format!("Position 4 must be a hyphen '-', got '{}'.", hyphen),
        });
        segments.push(SegmentInfo {
            position: "4".to_string(),
            label: "Separator".to_string(),
            value: hyphen.to_string(),
            meaning: "Invalid: must be '-'".to_string(),
            status: "error".to_string(),
        });
    }

    // 3. Digits [5-8]
    if is_all_ascii_digits(digits) {
        segments.push(SegmentInfo {
            position: "5-8".to_string(),
            label: "Number".to_string(),
            value: digits.to_string(),
            meaning: "4-digit LLPIN serial number".to_string(),
            status: "ok".to_string(),
        });
    } else {
        let bad_pos = find_non_digit_positions(digits, 5);
        errors.push(ValidationError {
            position: "5-8".to_string(),
            segment: "Number".to_string(),
            value: digits.to_string(),
            reason: format!(
                "Positions 5-8 must be 4 digits (0-9). Non-digit at position(s): {}.",
                bad_pos
            ),
        });
        segments.push(SegmentInfo {
            position: "5-8".to_string(),
            label: "Number".to_string(),
            value: digits.to_string(),
            meaning: "Invalid: must be 4 digits".to_string(),
            status: "error".to_string(),
        });
    }

    let valid = errors.is_empty();
    let error_category = if valid { None } else { Some("FORMAT".to_string()) };

    ValidationResult {
        valid,
        input: s.to_string(),
        kind: "LLPIN".to_string(),
        error_category,
        errors,
        warnings: Vec::new(),
        decoded: Some(DecodedInfo {
            entity_type: "LLP".to_string(),
            listing_status: None,
            industry_code: None,
            state_code: None,
            state_name: None,
            year: None,
            company_type_code: None,
            company_type_name: None,
            registration_number: None,
            note: Some(
                "LLPIN does not encode state, year of incorporation, or listing status."
                    .to_string(),
            ),
            segments,
        }),
        disclaimer: DISCLAIMER.to_string(),
    }
}

/// Helper: true if every character is an ASCII digit ('0'..='9').
fn is_all_ascii_digits(s: &str) -> bool {
    s.bytes().all(|b| b.is_ascii_digit())
}

/// Helper: true if every character is an ASCII uppercase/lowercase letter.
fn is_all_ascii_letters(s: &str) -> bool {
    s.bytes().all(|b| b.is_ascii_alphabetic())
}

/// Helper: return comma-separated 1-based positions of non-digits in a segment.
fn find_non_digit_positions(segment: &str, start_pos_1based: usize) -> String {
    segment
        .bytes()
        .enumerate()
        .filter(|(_, b)| !b.is_ascii_digit())
        .map(|(i, _)| (start_pos_1based + i).to_string())
        .collect::<Vec<_>>()
        .join(", ")
}

/// Helper: return comma-separated 1-based positions of non-letters in a segment.
fn find_non_letter_positions(segment: &str, start_pos_1based: usize) -> String {
    segment
        .bytes()
        .enumerate()
        .filter(|(_, b)| !b.is_ascii_alphabetic())
        .map(|(i, _)| (start_pos_1based + i).to_string())
        .collect::<Vec<_>>()
        .join(", ")
}

/// WebAssembly entry point called from JavaScript.
/// `max_year` is passed from JS via `new Date().getFullYear()`.
/// Returns a JSON string representing `ValidationResult`.
#[wasm_bindgen]
pub fn validate_id(input: &str, max_year: u32) -> String {
    let result = validate_id_core(input, max_year);
    serde_json::to_string(&result).unwrap_or_else(|_| {
        r#"{"valid":false,"input":"","kind":"UNKNOWN","error_category":"FORMAT","errors":[{"position":"all","segment":"Internal","value":"","reason":"Could not serialize result."}],"warnings":[],"decoded":null,"disclaimer":"Format check only. Does not confirm the company exists."}"#.to_string()
    })
}

/// Kept for quick smoke-testing if needed.
#[wasm_bindgen]
pub fn hello(name: &str) -> String {
    format!("Hello, {}! Rust + WASM is working.", name)
}

#[cfg(test)]
mod tests {
    use super::*;

    const TEST_YEAR: u32 = 2026;

    #[test]
    fn valid_cin_example() {
        let res = validate_id_core("L17110MH1973PLC019786", TEST_YEAR);
        assert!(res.valid);
        assert_eq!(res.kind, "CIN");
        assert!(res.errors.is_empty());
        assert!(res.warnings.is_empty());
        let decoded = res.decoded.unwrap();
        assert_eq!(decoded.entity_type, "Company");
        assert_eq!(decoded.listing_status.as_deref(), Some("Listed"));
        assert_eq!(decoded.industry_code.as_deref(), Some("17110"));
        assert_eq!(decoded.state_code.as_deref(), Some("MH"));
        assert_eq!(decoded.state_name.as_deref(), Some("Maharashtra"));
        assert_eq!(decoded.year.as_deref(), Some("1973"));
        assert_eq!(decoded.company_type_code.as_deref(), Some("PLC"));
        assert_eq!(
            decoded.company_type_name.as_deref(),
            Some("Public Limited Company")
        );
        assert_eq!(decoded.registration_number.as_deref(), Some("019786"));
    }

    #[test]
    fn trims_spaces_and_accepts_lowercase() {
        let res = validate_id_core("  u72200pn2015opc123456  ", TEST_YEAR);
        assert!(res.valid);
        assert_eq!(res.input, "U72200PN2015OPC123456");
        let decoded = res.decoded.unwrap();
        assert_eq!(decoded.state_name.as_deref(), Some("Maharashtra (RoC Pune)"));
        assert_eq!(decoded.company_type_name.as_deref(), Some("One Person Company"));
    }

    #[test]
    fn confirms_tz_and_npl_and_old_new_state_codes() {
        let res_tz = validate_id_core("U12345TZ2020NPL000001", TEST_YEAR);
        assert!(res_tz.valid);
        assert!(res_tz.warnings.is_empty());
        let d = res_tz.decoded.unwrap();
        assert_eq!(
            d.state_name.as_deref(),
            Some("Tamil Nadu (RoC Coimbatore)")
        );
        assert_eq!(
            d.company_type_name.as_deref(),
            Some("Not-for-Profit / Section 8 Company")
        );

        for (code, expected_name) in [
            ("OR", "Odisha"),
            ("OD", "Odisha"),
            ("TG", "Telangana"),
            ("TS", "Telangana"),
            ("UR", "Uttarakhand"),
            ("UT", "Uttarakhand"),
        ] {
            let cin = format!("U12345{}2021PTC000001", code);
            let res = validate_id_core(&cin, TEST_YEAR);
            assert!(res.valid, "Expected valid for state code {}", code);
            assert!(res.warnings.is_empty(), "Unexpected warning for {}", code);
            assert_eq!(
                res.decoded.unwrap().state_name.as_deref(),
                Some(expected_name),
                "Unexpected state name for {}",
                code
            );
        }
    }

    #[test]
    fn unknown_state_and_type_codes_warn_not_fail() {
        let res = validate_id_core("U12345ME2020XYZ000001", TEST_YEAR);
        assert!(res.valid);
        assert!(res.errors.is_empty());
        assert_eq!(res.warnings.len(), 2);
        assert!(res.warnings[0].message.contains("Unrecognised code"));
        assert!(res.warnings[1].message.contains("Unrecognised code"));
    }

    #[test]
    fn excluded_codes_warn_not_fail() {
        for code in ["ME", "MR", "AD", "BH", "MI"] {
            let cin = format!("U12345{}2020PTC000001", code);
            let res = validate_id_core(&cin, TEST_YEAR);
            assert!(res.valid, "Excluded code {} should still be valid", code);
            assert_eq!(res.warnings.len(), 1);
            assert!(res.warnings[0].message.contains("Unrecognised code"));
        }
    }

    #[test]
    fn cin_errors_report_exact_positions() {
        let res = validate_id_core("X17A10M1197YPL101978Z", TEST_YEAR);
        assert!(!res.valid);
        assert_eq!(res.error_category.as_deref(), Some("FORMAT"));
        assert_eq!(res.errors.len(), 6);
        assert_eq!(res.errors[0].position, "1");
        assert_eq!(res.errors[1].position, "2-6");
        assert!(res.errors[1].reason.contains("4"));
        assert_eq!(res.errors[2].position, "7-8");
        assert!(res.errors[2].reason.contains("8"));
        assert_eq!(res.errors[3].position, "9-12");
        assert!(res.errors[3].reason.contains("12"));
        assert_eq!(res.errors[4].position, "13-15");
        assert!(res.errors[4].reason.contains("15"));
        assert_eq!(res.errors[5].position, "16-21");
        assert!(res.errors[5].reason.contains("21"));
    }

    #[test]
    fn valid_llpin_has_no_state_year_listing() {
        let res = validate_id_core("aaa-1234", TEST_YEAR);
        assert!(res.valid);
        assert_eq!(res.kind, "LLPIN");
        assert_eq!(res.input, "AAA-1234");
        let decoded = res.decoded.unwrap();
        assert_eq!(decoded.entity_type, "LLP");
        assert!(decoded.state_code.is_none());
        assert!(decoded.year.is_none());
        assert!(decoded.listing_status.is_none());
        assert!(decoded.note.unwrap().contains("does not encode state"));
    }

    #[test]
    fn invalid_llpin_reports_exact_positions() {
        let res = validate_id_core("A1A_12B4", TEST_YEAR);
        assert!(!res.valid);
        assert_eq!(res.kind, "LLPIN");
        assert_eq!(res.errors.len(), 3);
        assert_eq!(res.errors[0].position, "1-3");
        assert_eq!(res.errors[1].position, "4");
        assert_eq!(res.errors[2].position, "5-8");
    }

    #[test]
    fn empty_wrong_length_and_very_long_inputs() {
        let empty = validate_id_core("   ", TEST_YEAR);
        assert!(!empty.valid);
        assert_eq!(empty.error_category.as_deref(), Some("EMPTY"));

        let short = validate_id_core("ABC123", TEST_YEAR);
        assert!(!short.valid);
        assert_eq!(short.error_category.as_deref(), Some("FORMAT"));
        assert!(short.errors[0].reason.contains("6"));

        let long_str = "A".repeat(100);
        let too_long = validate_id_core(&long_str, TEST_YEAR);
        assert!(!too_long.valid);
        assert_eq!(too_long.error_category.as_deref(), Some("TOO_LONG"));
    }

    #[test]
    fn rejects_non_ascii_safely_without_panicking() {
        // Multi-byte UTF-8 chars (21 bytes would panic if sliced directly!)
        let res = validate_id_core("L17110MH1973PLC01978₹", TEST_YEAR);
        assert!(!res.valid);
        assert_eq!(res.error_category.as_deref(), Some("NON_ASCII"));
        assert_eq!(res.errors[0].position, "21");
    }

    #[test]
    fn rejects_zero_year_and_future_year() {
        let zero = validate_id_core("L17110MH0000PLC019786", TEST_YEAR);
        assert!(!zero.valid);
        assert_eq!(zero.errors.len(), 1);
        assert_eq!(zero.errors[0].position, "9-12");
        assert!(zero.errors[0].reason.contains("0000"));

        let future = validate_id_core("L17110MH2099PLC019786", TEST_YEAR);
        assert!(!future.valid);
        assert_eq!(future.errors.len(), 1);
        assert_eq!(future.errors[0].position, "9-12");
        assert!(future.errors[0].reason.contains("future"));
    }

    #[test]
    fn allows_current_year_and_rejects_next_year() {
        let current_year = 2027u32;
        let cin_now = format!("L17110MH{}PLC019786", current_year);
        let ok = validate_id_core(&cin_now, current_year);
        assert!(ok.valid, "Expected current year {} to be valid", current_year);
        assert!(ok.errors.is_empty());

        let next_year = current_year + 1;
        let cin_next = format!("L17110MH{}PLC019786", next_year);
        let bad = validate_id_core(&cin_next, current_year);
        assert!(!bad.valid, "Expected next year {} to be invalid", next_year);
        assert_eq!(bad.errors[0].position, "9-12");
        assert!(bad.errors[0].reason.contains("future"));
    }

    #[test]
    fn rejects_spaces_or_hyphens_inside_cin() {
        let spaces = validate_id_core("L17110 MH 1973 PLC 019786", TEST_YEAR);
        assert!(!spaces.valid);
        assert_eq!(spaces.kind, "CIN");
        assert!(spaces.errors[0].reason.contains("spaces or hyphens"));

        let hyphens = validate_id_core("L17110-MH-1973-PLC-019786", TEST_YEAR);
        assert!(!hyphens.valid);
        assert_eq!(hyphens.kind, "CIN");
        assert!(hyphens.errors[0].reason.contains("spaces or hyphens"));
    }

    #[test]
    fn detects_llpin_missing_hyphen() {
        let res = validate_id_core("AAA1234", TEST_YEAR);
        assert!(!res.valid);
        assert_eq!(res.kind, "LLPIN");
        assert_eq!(res.errors[0].position, "4");
        assert!(res.errors[0].reason.contains("Missing hyphen"));
    }

    #[test]
    fn rejects_all_zero_registration_number() {
        let res = validate_id_core("L17110MH1973PLC000000", TEST_YEAR);
        assert!(!res.valid);
        assert_eq!(res.errors.len(), 1);
        assert_eq!(res.errors[0].position, "16-21");
        assert!(res.errors[0].reason.contains("000000"));
    }

    #[test]
    fn reports_missing_or_extra_chars_near_21() {
        let short_20 = validate_id_core("L17110MH1973PLC01978", TEST_YEAR);
        assert!(!short_20.valid);
        assert!(short_20.errors[0].reason.contains("1 character missing"));

        let long_22 = validate_id_core("L17110MH1973PLC0197861", TEST_YEAR);
        assert!(!long_22.valid);
        assert!(long_22.errors[0].reason.contains("1 extra character"));
    }
}
