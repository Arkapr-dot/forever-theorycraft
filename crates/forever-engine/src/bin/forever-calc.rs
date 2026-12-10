use forever_data::{MAX_BYTES, bytes, decode, load_validated};
use forever_engine::{
    Character,
    calculation::{Gap, Outcome, Request, Response, calculate},
    composition::StatResult,
};
use serde::Deserialize;
use std::{
    env,
    ffi::OsStr,
    fs::File,
    io::{self, Read, Write},
    process::ExitCode,
};

/// Read the revision fields shared with the existing stored Profile envelope.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Profile {
    revision_id: String,
    document: Character,
}

fn read<T>(path: &OsStr, parse: fn(&[u8]) -> Result<T, String>) -> Result<T, String> {
    let file = File::open(path).map_err(|e| e.to_string())?;
    let mut buffer = Vec::new();
    file.take(MAX_BYTES as u64 + 1)
        .read_to_end(&mut buffer)
        .map_err(|e| e.to_string())?;
    parse(&buffer)
}

fn emit(response: &Response<'_>, code: u8) -> ExitCode {
    let output = bytes(response).and_then(|mut data| {
        data.push(b'\n');
        io::stdout()
            .lock()
            .write_all(&data)
            .map_err(|e| e.to_string())
    });
    if let Err(message) = output {
        eprintln!("{message}");
        return ExitCode::FAILURE;
    }
    ExitCode::from(code)
}

fn invalid(request: Option<&Request>, input: &'static str, message: String) -> ExitCode {
    emit(
        &Response::unavailable(request, Gap::InvalidInput { input, message }),
        1,
    )
}

fn main() -> ExitCode {
    let args: Vec<_> = env::args_os().skip(1).collect();
    let [request_path, profile_path, pack_path] = args.as_slice() else {
        return invalid(
            None,
            "arguments",
            "Usage: forever-calc REQUEST.json PROFILE.json PACK.json".into(),
        );
    };
    let request: Request = match read(request_path, decode) {
        Ok(request) => request,
        Err(e) => return invalid(None, "request", e),
    };
    let profile: Profile = match read(profile_path, decode) {
        Ok(profile) => profile,
        Err(e) => return invalid(Some(&request), "profile", e),
    };
    let pack = match read(pack_path, load_validated) {
        Ok(pack) => pack,
        Err(e) => return invalid(Some(&request), "pack", e),
    };
    let response = calculate(&request, &profile.revision_id, &profile.document, &pack);
    let code = match &response.outcome {
        Outcome::Calculated(_) => 0,
        Outcome::Damage(trace) => {
            if trace.has_gaps() {
                2
            } else {
                0
            }
        }
        Outcome::Statistics { statistics, .. } => match request.statistic.as_deref() {
            Some("characterStats") => 0,
            Some(id) if matches!(statistics.get(id), Some(StatResult::Available(_))) => 0,
            _ => 2,
        },
        Outcome::Unavailable { .. } => 2,
    };
    emit(&response, code)
}
