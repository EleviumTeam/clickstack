#![cfg(target_arch = "wasm32")]
use click_core::language::{AdvanceTimeInput as AdvanceLanguageTimeInput,
    ApplyCommandInput as ApplyLanguageCommandInput, CommandInput as LanguageCommand,
    Diagnostic as LanguageDiagnostic, LoadVerifiedProgramInput, LoaderPolicy,
    ProjectInput as ProjectLanguageInput, Session as LanguageSession,
    StartSessionInput as StartLanguageSessionInput, VerifiedArtifact};
use serde_json::{Value,json};
use std::cell::RefCell;
use std::collections::BTreeMap;

struct Browser {
    emergency_response: [u8; 512],
    emergency_response_len: usize,
    input: Vec<u8>,
    language_input_channel: Option<LanguageInputChannel>,
    language_programs: BTreeMap<u32, VerifiedArtifact>,
    language_sessions: BTreeMap<u32, LanguageSession>,
    language_error_root: Option<String>,
    next_language_handle: u32,
    response: Vec<u8>,
    response_is_emergency: bool,
}

impl Default for Browser {
    fn default() -> Self {
        Self {
            emergency_response: [0; 512],
            emergency_response_len: 0,
            input: Vec::new(),
            language_input_channel: None,
            language_programs: BTreeMap::new(),
            language_sessions: BTreeMap::new(),
            language_error_root: None,
            next_language_handle: 1,
            response: Vec::new(),
            response_is_emergency: false,
        }
    }
}

thread_local! {
    static BROWSER: RefCell<Browser> = RefCell::default();
}

#[unsafe(no_mangle)]
pub extern "C" fn response_ptr() -> *const u8 {
    BROWSER.with_borrow(|browser| {
        if browser.response_is_emergency {
            browser.emergency_response.as_ptr()
        } else if browser.response.is_empty() {
            std::ptr::null()
        } else {
            browser.response.as_ptr()
        }
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn response_len() -> usize {
    BROWSER.with_borrow(|browser| {
        if browser.response_is_emergency {
            browser.emergency_response_len
        } else {
            browser.response.len()
        }
    })
}

const LANGUAGE_INPUT_LIMIT: usize = 262_144;
const LANGUAGE_PROGRAM_INPUT_LIMIT_V2: usize = 2_097_152;
#[derive(Clone, Copy, PartialEq, Eq)]
enum LanguageInputChannel {
    LegacyV1,
    WideProgramV2,
}
impl LanguageInputChannel {
    fn limit(self) -> usize {
        match self {
            Self::LegacyV1 => LANGUAGE_INPUT_LIMIT,
            Self::WideProgramV2 => LANGUAGE_PROGRAM_INPUT_LIMIT_V2,
        }
    }
}
const LANGUAGE_PROJECTION_LIMIT: usize = 262_144;
const EMERGENCY_WIRE_INVALID: &[u8] = b"{\"diagnostics\":[{\"code\":\"CL_WIRE_INVALID\",\"details\":{\"detail\":\"canonical_input_bytes\"},\"message\":\"CL_WIRE_INVALID\",\"path\":\"$\"}],\"ok\":false,\"program_root\":\"0000000000000000000000000000000000000000000000000000000000000000\"}";
const EMERGENCY_INPUT_LIMIT: &[u8] = b"{\"diagnostics\":[{\"code\":\"CL_RESOURCE_LIMIT\",\"details\":{\"detail\":\"canonical_input_bytes\"},\"message\":\"CL_RESOURCE_LIMIT\",\"path\":\"$\"}],\"ok\":false,\"program_root\":\"0000000000000000000000000000000000000000000000000000000000000000\"}";
const EMERGENCY_LINEAR_MEMORY: &[u8] = b"{\"diagnostics\":[{\"code\":\"CL_RESOURCE_LIMIT\",\"details\":{\"detail\":\"linear_memory_bytes\"},\"message\":\"CL_RESOURCE_LIMIT\",\"path\":\"$\"}],\"ok\":false,\"program_root\":\"0000000000000000000000000000000000000000000000000000000000000000\"}";

#[unsafe(no_mangle)]
pub extern "C" fn reserve(length: i32) -> *mut u8 {
    reserve_language_input(length, LanguageInputChannel::LegacyV1)
}
#[unsafe(no_mangle)]
pub extern "C" fn reserve_program_v2(length: i32) -> *mut u8 {
    reserve_language_input(length, LanguageInputChannel::WideProgramV2)
}
fn reserve_language_input(length: i32, channel: LanguageInputChannel) -> *mut u8 {
    BROWSER.with_borrow_mut(|browser| {
        browser.response.clear();
        browser.response_is_emergency = false;
        browser.input.clear();
        browser.language_input_channel = None;
        let Ok(length) = usize::try_from(length) else {
            browser.write_emergency(EMERGENCY_WIRE_INVALID);
            return std::ptr::null_mut();
        };
        if length == 0 || length > channel.limit() {
            let response = if length == 0 {
                EMERGENCY_WIRE_INVALID
            } else {
                EMERGENCY_INPUT_LIMIT
            };
            browser.write_emergency(response);
            return std::ptr::null_mut();
        }
        if browser.input.try_reserve_exact(length).is_err() {
            browser.write_emergency(EMERGENCY_LINEAR_MEMORY);
            return std::ptr::null_mut();
        }
        browser.input.resize(length, 0);
        browser.language_input_channel = Some(channel);
        browser.input.as_mut_ptr()
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn load_verified_program(pointer: i32, length: i32) -> i32 {
    load_language_program(pointer, length, LanguageInputChannel::LegacyV1, 1, 1)
}
#[unsafe(no_mangle)]
pub extern "C" fn load_verified_program_v2(pointer: i32, length: i32) -> i32 {
    load_language_program(pointer, length, LanguageInputChannel::WideProgramV2, 2, 2)
}
fn load_language_program(
    pointer: i32,
    length: i32,
    channel: LanguageInputChannel,
    protocol: u32,
    language: u32,
) -> i32 {
    language_operation_channel(pointer, length, channel, |browser, bytes| {
        let input: LoadVerifiedProgramInput = click_core::language::parse_canonical_wire(bytes)?;
        if input.protocol_version != protocol {
            return Err(LanguageDiagnostic::new(
                "CL_UNKNOWN_SCHEMA",
                "protocol_version",
            ));
        }
        if input.admissibility_receipt.language_version != language
            || input.qualification_manifest.language_version != language
        {
            return Err(LanguageDiagnostic::new(
                "CL_QUALIFICATION_REQUIRED",
                "receipt identity",
            ));
        }
        // The wide channel enlarges the envelope, never the source-program budget.
        if channel == LanguageInputChannel::WideProgramV2 {
            let encoded = input.program_bytes_base64.as_bytes();
            let padding = encoded
                .iter()
                .rev()
                .take_while(|byte| **byte == b'=')
                .count();
            let decoded_len = (encoded.len() / 4 * 3).saturating_sub(padding);
            if decoded_len > click_core::language::PROGRAM_MAX_BYTES {
                return Err(LanguageDiagnostic::new(
                    "CL_RESOURCE_LIMIT",
                    "program_bytes",
                ));
            }
        }
        let program_bytes = decode_base64(&input.program_bytes_base64)?;
        let receipt_bytes = serde_json::to_vec(&input.admissibility_receipt)
            .map_err(|error| LanguageDiagnostic::new("CL_WIRE_INVALID", error.to_string()))?;
        let manifest_bytes = serde_json::to_vec(&input.qualification_manifest)
            .map_err(|error| LanguageDiagnostic::new("CL_WIRE_INVALID", error.to_string()))?;
        let artifact = VerifiedArtifact::load(
            &program_bytes,
            &receipt_bytes,
            &manifest_bytes,
            &input.application_path,
            &input.authority,
            language_loader_policy(),
        )?;
        let program_root = artifact.program_root.clone();
        browser.language_error_root = Some(program_root.clone());
        let handle = browser.allocate_language_handle()?;
        browser.language_programs.insert(handle, artifact);
        Ok((
            program_root,
            json!({"kind":"PROGRAM_LOADED","program_handle":handle}),
        ))
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn start_session(pointer: i32, length: i32) -> i32 {
    language_operation(pointer, length, |browser, bytes| {
        let input: StartLanguageSessionInput = click_core::language::parse_canonical_wire(bytes)?;
        let artifact = browser
            .language_programs
            .get(&input.program_handle)
            .cloned()
            .ok_or_else(|| LanguageDiagnostic::new("CL_WIRE_INVALID", "program_handle"))?;
        let root = artifact.program_root.clone();
        browser.language_error_root = Some(root.clone());
        let session = LanguageSession::start_with_root(
            artifact.program,
            root.clone(),
            input.session_id,
            Some(input.initial_state),
        )?;
        let handle = browser.allocate_language_handle()?;
        browser.language_sessions.insert(handle, session);
        Ok((
            root,
            json!({"kind":"SESSION_STARTED","session_handle":handle}),
        ))
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn apply_command(pointer: i32, length: i32) -> i32 {
    language_operation(pointer, length, |browser, bytes| {
        let input: ApplyLanguageCommandInput = click_core::language::parse_canonical_wire(bytes)?;
        let root = browser
            .language_sessions
            .get(&input.session_handle)
            .map(|session| session.program_root().to_string())
            .ok_or_else(|| LanguageDiagnostic::new("CL_WIRE_INVALID", "session_handle"))?;
        browser.language_error_root = Some(root);
        let session = browser
            .language_sessions
            .get_mut(&input.session_handle)
            .expect("checked session handle");
        let receipt = session.apply_command(LanguageCommand {
            command_id: input.command_id,
            event_id: input.event_id,
            expected_state_version: input.expected_state_version,
            input: input.input,
        })?;
        let root = receipt.program_root.clone();
        let projection = session.default_projection()?;
        Ok((
            root,
            json!({"kind":"COMMAND_APPLIED","projection":projection,"receipt":receipt}),
        ))
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn advance_time(pointer: i32, length: i32) -> i32 {
    language_operation(pointer, length, |browser, bytes| {
        let input: AdvanceLanguageTimeInput = click_core::language::parse_canonical_wire(bytes)?;
        let root = browser
            .language_sessions
            .get(&input.session_handle)
            .map(|session| session.program_root().to_string())
            .ok_or_else(|| LanguageDiagnostic::new("CL_WIRE_INVALID", "session_handle"))?;
        browser.language_error_root = Some(root);
        let session = browser
            .language_sessions
            .get_mut(&input.session_handle)
            .expect("checked session handle");
        let receipts = session.advance_time(input.authoritative_now_ms)?;
        let root = session.program_root().to_string();
        let projection = session.default_projection()?;
        Ok((
            root,
            json!({"kind":"TIME_ADVANCED","projection":projection,"receipts":receipts}),
        ))
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn project(pointer: i32, length: i32) -> i32 {
    language_operation(pointer, length, |browser, bytes| {
        let input: ProjectLanguageInput = click_core::language::parse_canonical_wire(bytes)?;
        let root = browser
            .language_sessions
            .get(&input.session_handle)
            .map(|session| session.program_root().to_string())
            .ok_or_else(|| LanguageDiagnostic::new("CL_WIRE_INVALID", "session_handle"))?;
        browser.language_error_root = Some(root);
        let session = browser
            .language_sessions
            .get(&input.session_handle)
            .expect("checked session handle");
        let projection = session.project(&input.projection_id)?;
        let root = session.program_root().to_string();
        Ok((root, json!({"kind":"PROJECTION","projection":projection})))
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn response_release() {
    BROWSER.with_borrow_mut(|browser| {
        browser.response.clear();
        browser.emergency_response_len = 0;
        browser.response_is_emergency = false;
    });
}

impl Browser {
    fn write_emergency(&mut self, bytes: &'static [u8]) {
        debug_assert!(bytes.len() <= self.emergency_response.len());
        self.emergency_response[..bytes.len()].copy_from_slice(bytes);
        self.emergency_response_len = bytes.len();
        self.response_is_emergency = true;
    }

    fn allocate_language_handle(&mut self) -> Result<u32, LanguageDiagnostic> {
        let handle = self.next_language_handle;
        self.next_language_handle = self
            .next_language_handle
            .checked_add(1)
            .ok_or_else(|| LanguageDiagnostic::new("CL_RESOURCE_LIMIT", "handles"))?;
        if handle == 0 {
            return Err(LanguageDiagnostic::new("CL_RESOURCE_LIMIT", "handles"));
        }
        Ok(handle)
    }

    fn write_language_error(&mut self, diagnostic: LanguageDiagnostic, root: Option<&str>) {
        self.write(json!({
            "diagnostics":[diagnostic],
            "ok":false,
            "program_root":root.unwrap_or("0000000000000000000000000000000000000000000000000000000000000000")
        }));
    }

    fn write_language_success(&mut self, root: String, payload: Value) -> i32 {
        if payload
            .get("projection")
            .and_then(|projection| serde_json::to_vec(projection).ok())
            .is_some_and(|bytes| bytes.len() > LANGUAGE_PROJECTION_LIMIT)
        {
            self.write_language_error(
                LanguageDiagnostic::new("CL_RESOURCE_LIMIT", "projection_bytes"),
                Some(&root),
            );
            return 1;
        }
        self.write(json!({
            "diagnostics":[],
            "ok":true,
            "payload":payload,
            "program_root":root
        }));
        0
    }

    fn write(&mut self, value: Value) {
        self.response = serde_json::to_vec(&value).expect("language response is serializable");
        self.response_is_emergency = false;
    }
}

fn language_operation(
    pointer: i32,
    length: i32,
    operation: impl FnOnce(&mut Browser, &[u8]) -> Result<(String, Value), LanguageDiagnostic>,
) -> i32 {
    language_operation_channel(pointer, length, LanguageInputChannel::LegacyV1, operation)
}
fn language_operation_channel(
    pointer: i32,
    length: i32,
    channel: LanguageInputChannel,
    operation: impl FnOnce(&mut Browser, &[u8]) -> Result<(String, Value), LanguageDiagnostic>,
) -> i32 {
    BROWSER.with_borrow_mut(|browser| {
        let requested_pointer = usize::try_from(pointer).ok();
        let requested_length = usize::try_from(length).ok();
        let actual_pointer = browser.input.as_ptr() as usize;
        if requested_pointer != Some(actual_pointer)
            || requested_length != Some(browser.input.len())
            || browser.input.is_empty()
            || browser.input.len() > channel.limit()
            || browser.language_input_channel != Some(channel)
        {
            // A reservation authorizes only the immediately following operation attempt.
            // Failed pointer/length/channel checks consume it too.
            browser.input.clear();
            browser.language_input_channel = None;
            browser.write_language_error(
                LanguageDiagnostic::new("CL_WIRE_INVALID", "input buffer"),
                None,
            );
            return 1;
        }
        let bytes = browser.input.clone();
        browser.input.clear();
        browser.language_input_channel = None;
        browser.language_error_root = None;
        match operation(browser, &bytes) {
            Ok((root, payload)) => {
                let status = browser.write_language_success(root, payload);
                browser.language_error_root = None;
                status
            }
            Err(error) => {
                let root = browser.language_error_root.take();
                browser.write_language_error(error, root.as_deref());
                1
            }
        }
    })
}

fn language_loader_policy() -> LoaderPolicy {
    if option_env!("CLICKSTACK_LANGUAGE_CONTRACT_TEST") == Some("1") {
        LoaderPolicy::ContractQualification
    } else {
        LoaderPolicy::Production
    }
}

fn decode_base64(value: &str) -> Result<Vec<u8>, LanguageDiagnostic> {
    if value.len() % 4 != 0 {
        return Err(LanguageDiagnostic::new("CL_WIRE_INVALID", "base64"));
    }
    let mut output = Vec::with_capacity(value.len() / 4 * 3);
    for chunk in value.as_bytes().chunks(4) {
        let mut sextets = [0_u8; 4];
        let mut padding = 0;
        for (index, byte) in chunk.iter().copied().enumerate() {
            sextets[index] = match byte {
                b'A'..=b'Z' => byte - b'A',
                b'a'..=b'z' => byte - b'a' + 26,
                b'0'..=b'9' => byte - b'0' + 52,
                b'+' => 62,
                b'/' => 63,
                b'=' if index >= 2 => {
                    padding += 1;
                    0
                }
                _ => return Err(LanguageDiagnostic::new("CL_WIRE_INVALID", "base64")),
            };
        }
        if padding > 2 || (padding > 0 && chunk[3] != b'=') {
            return Err(LanguageDiagnostic::new("CL_WIRE_INVALID", "base64 padding"));
        }
        output.push((sextets[0] << 2) | (sextets[1] >> 4));
        if padding < 2 {
            output.push((sextets[1] << 4) | (sextets[2] >> 2));
        }
        if padding == 0 {
            output.push((sextets[2] << 6) | sextets[3]);
        }
    }
    Ok(output)
}
