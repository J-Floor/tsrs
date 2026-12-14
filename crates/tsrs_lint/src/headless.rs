//! Headless mode compatibility helpers for `J-Floor/tsgolint` (`cmd/tsgolint/headless.go`)
//! and `J-OS` (`packages/lint-typed/`).
//!
//! Core headless execution lives in `crate::cli`, `crate::payload`, `crate::protocol`, and
//! `crate::engine`. This module isolates J-OS / `tsgolint` Go-`flag` CLI compatibility and
//! in-process headless helpers so upstream `cli.rs` stays merge-conflict-free.

use tsrs_core::json::{self, Value};

use crate::engine::{self, Options};
use crate::payload::Payload;
use crate::protocol::{self, MessageType};

/// Outcome of attempting to parse a Go-`flag`-compatible headless flag that upstream
/// `cli::run` does not natively recognize.
pub enum CompatFlag {
    /// Flag matched and updated `options` (consuming an extra argument from `args` if needed).
    Handled,
    /// Flag was not a `tsgolint` compatibility flag.
    Unknown,
    /// Flag was recognized but had an invalid or missing value.
    Error(String),
}

/// Parses `J-Floor/tsgolint` `cmd/tsgolint/headless.go` Go-`flag` syntax:
/// - `-debug=<opts>` / `--debug=<opts>` (comma-separated; accepts `"timings"`)
/// - `-fix=<bool>` / `--fix=<bool>`
/// - `-fix-suggestions=<bool>` / `--fix-suggestions=<bool>`
/// - `-trace` / `-cpuprof` / `-heap` / `-allocs` (with `=path` or separate argument; accepted
///   as no-ops for CLI flag parity with Go `tsgolint headless`)
pub fn parse_compat_flag(
    arg: &str,
    args: &mut impl Iterator<Item = String>,
    options: &mut Options,
) -> CompatFlag {
    let trimmed = arg.strip_prefix("--").or_else(|| arg.strip_prefix('-'));
    let Some(flag) = trimmed else {
        return CompatFlag::Unknown;
    };

    if let Some(value) = flag.strip_prefix("debug=") {
        return match parse_debug_timings(value) {
            Ok(timings) => {
                options.debug_timings = timings;
                CompatFlag::Handled
            }
            Err(error) => CompatFlag::Error(error),
        };
    }

    if let Some(value) = flag.strip_prefix("fix=") {
        return match parse_go_bool(value) {
            Some(enabled) => {
                options.fix = enabled;
                CompatFlag::Handled
            }
            None => CompatFlag::Error(format!("invalid boolean value {value:?} for -fix")),
        };
    }

    if let Some(value) = flag.strip_prefix("fix-suggestions=") {
        return match parse_go_bool(value) {
            Some(enabled) => {
                options.fix_suggestions = enabled;
                CompatFlag::Handled
            }
            None => {
                CompatFlag::Error(format!("invalid boolean value {value:?} for -fix-suggestions"))
            }
        };
    }

    for profile_flag in ["trace", "cpuprof", "heap", "allocs"] {
        if flag == profile_flag {
            return if args.next().is_some() {
                CompatFlag::Handled
            } else {
                CompatFlag::Error(format!("flag needs an argument: -{profile_flag}"))
            };
        }
        if flag.starts_with(profile_flag)
            && flag.as_bytes().get(profile_flag.len()) == Some(&b'=')
        {
            return CompatFlag::Handled;
        }
    }

    CompatFlag::Unknown
}

fn parse_debug_timings(raw: &str) -> Result<bool, String> {
    let mut timings = false;
    for part in raw.split(',') {
        if part.is_empty() {
            continue;
        }
        match part {
            "timings" => timings = true,
            other => return Err(format!("unknown debug option {other:?}")),
        }
    }
    Ok(timings)
}

fn parse_go_bool(raw: &str) -> Option<bool> {
    match raw {
        "1" | "t" | "T" | "true" | "TRUE" | "True" => Some(true),
        "0" | "f" | "F" | "false" | "FALSE" | "False" => Some(false),
        _ => None,
    }
}

/// Decodes the framed binary protocol written by `tsrs-lint headless`
/// (`[4-byte LE length][1-byte MessageType][UTF-8 JSON payload]`).
pub fn decode_frames(mut bytes: &[u8]) -> Result<Vec<(MessageType, Value)>, String> {
    let mut frames = Vec::new();
    while !bytes.is_empty() {
        if bytes.len() < 5 {
            return Err("truncated frame header".into());
        }
        let length = u32::from_le_bytes(
            bytes[..4].try_into().expect("slice length checked to be at least 5"),
        ) as usize;
        let message_type = match bytes[4] {
            0 => MessageType::Error,
            1 => MessageType::Diagnostic,
            2 => MessageType::Timing,
            other => return Err(format!("unknown frame message type: {other}")),
        };
        if bytes.len() < 5 + length {
            return Err("truncated frame payload".into());
        }
        let body_str = std::str::from_utf8(&bytes[5..5 + length])
            .map_err(|err| format!("frame payload is not valid UTF-8: {err}"))?;
        let value =
            json::unmarshal(body_str).map_err(|err| format!("frame payload is not JSON: {err}"))?;
        frames.push((message_type, value));
        bytes = &bytes[5 + length..];
    }
    Ok(frames)
}

/// Runs a V2 headless `Payload` in-process on a large-stack thread and returns the decoded frames.
pub fn run_payload(
    payload: Payload,
    options: Options,
    cwd: String,
) -> Result<Vec<(MessageType, Value)>, String> {
    let handle = std::thread::Builder::new()
        .name("tsrs-lint-headless".into())
        .stack_size(64 * 1024 * 1024)
        .spawn(move || -> Result<Vec<u8>, String> {
            let mut buffer = Vec::new();
            engine::run(&payload, options, &cwd, &mut buffer)?;
            Ok(buffer)
        })
        .map_err(|err| format!("failed to spawn headless worker thread: {err}"))?;
    let bytes = handle.join().map_err(|_| "headless worker thread panicked".to_owned())??;
    decode_frames(&bytes)
}

/// Convenience helper for converting a JSON string into a `Payload` and running it via `engine::run`.
pub fn run_json(
    payload_json: &str,
    options: Options,
    cwd: &str,
) -> Result<Vec<(MessageType, Value)>, String> {
    let payload = crate::payload::deserialize_payload(payload_json)?;
    let _ = protocol::MessageType::Diagnostic;
    run_payload(payload, options, cwd.to_owned())
}
