use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{
    collections::{HashMap, VecDeque},
    env, fs,
    io::{Read, Write},
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    sync::{mpsc, Mutex, MutexGuard, OnceLock},
    thread,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

const FIVE_HOURS_MINUTES: u64 = 5 * 60;
const WEEKLY_MINUTES: u64 = 7 * 24 * 60;
const RESPONSE_TIMEOUT: Duration = Duration::from_secs(20);
const MAX_JSONL_LINE_BYTES: usize = 32 * 1024;
const MAX_RESPONSE_BYTES: usize = 128 * 1024;
const MAX_CREDIT_BALANCE_BYTES: usize = 16;
const MAX_RESET_TIMESTAMP: i64 = 4_102_444_800; // 2100-01-01 UTC
const CHILD_REAP_TIMEOUT: Duration = Duration::from_secs(2);

static ACTIVE_CHILD: OnceLock<Mutex<Option<Child>>> = OnceLock::new();
static OPERATION: Mutex<()> = Mutex::new(());

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum WindowKind {
    FiveHours,
    Weekly,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UsageWindow {
    pub kind: WindowKind,
    pub used_percent: f64,
    pub remaining_percent: u8,
    pub resets_at: Option<i64>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Credits {
    pub has_credits: bool,
    pub unlimited: bool,
    pub balance: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LimitingWindow {
    pub kind: WindowKind,
    pub remaining_percent: u8,
    pub resets_at: Option<i64>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CodexUsage {
    pub five_hours: Option<UsageWindow>,
    pub weekly: Option<UsageWindow>,
    pub credits: Option<Credits>,
    pub limiting_window: LimitingWindow,
    pub fetched_at: i64,
}

#[derive(Debug, PartialEq, Eq)]
pub enum FetchError {
    Unavailable,
    Missing,
    SignInRequired,
    Timeout,
    InvalidResponse,
    Source,
    Busy,
    Unsupported,
    Network,
    OtherAuth,
}

impl FetchError {
    pub fn message(&self) -> &str {
        match self {
            Self::Missing => "connection.missing",
            Self::Unavailable => "connection.noUsage",
            Self::SignInRequired => "connection.signInRequired",
            Self::Timeout => "connection.timeout",
            Self::InvalidResponse => "connection.invalidResponse",
            Self::Source => "connection.error",
            Self::Busy => "connection.checking",
            Self::Unsupported => "connection.unsupported",
            Self::Network => "connection.network",
            Self::OtherAuth => "connection.otherAuth",
        }
    }
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct RateLimitsResponse {
    rate_limits: Option<RateLimitSnapshot>,
    #[serde(default)]
    rate_limits_by_limit_id: HashMap<String, RateLimitSnapshot>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct RateLimitSnapshot {
    primary: Option<SourceWindow>,
    secondary: Option<SourceWindow>,
    credits: Option<SourceCredits>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct SourceWindow {
    used_percent: f64,
    window_duration_mins: Option<u64>,
    resets_at: Option<i64>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct SourceCredits {
    has_credits: bool,
    unlimited: bool,
    balance: String,
}

fn remaining_percent(used_percent: f64) -> u8 {
    let used_percent = if used_percent.is_finite() {
        used_percent.clamp(0.0, 100.0)
    } else {
        0.0
    };
    (100.0 - used_percent).round() as u8
}

fn normalize_window(source: &SourceWindow, kind: WindowKind) -> UsageWindow {
    UsageWindow {
        kind,
        used_percent: if source.used_percent.is_finite() {
            source.used_percent.clamp(0.0, 100.0)
        } else {
            0.0
        },
        remaining_percent: remaining_percent(source.used_percent),
        resets_at: source
            .resets_at
            .filter(|timestamp| (0..=MAX_RESET_TIMESTAMP).contains(timestamp)),
    }
}

fn normalize_response(
    response: RateLimitsResponse,
    fetched_at: i64,
) -> Result<CodexUsage, FetchError> {
    let snapshot = response
        .rate_limits_by_limit_id
        .get("codex")
        .cloned()
        .or(response.rate_limits)
        .ok_or(FetchError::Unavailable)?;

    let windows = [snapshot.primary.as_ref(), snapshot.secondary.as_ref()];
    let five_hours = windows
        .iter()
        .flatten()
        .find(|window| window.window_duration_mins == Some(FIVE_HOURS_MINUTES))
        .map(|window| normalize_window(window, WindowKind::FiveHours));
    let weekly = windows
        .iter()
        .flatten()
        .find(|window| window.window_duration_mins == Some(WEEKLY_MINUTES))
        .map(|window| normalize_window(window, WindowKind::Weekly));

    let limiting = match (&five_hours, &weekly) {
        (Some(five_hours), Some(weekly)) => {
            if five_hours.remaining_percent <= weekly.remaining_percent {
                five_hours
            } else {
                weekly
            }
        }
        (Some(five_hours), None) => five_hours,
        (None, Some(weekly)) => weekly,
        (None, None) => return Err(FetchError::Unavailable),
    };
    let limiting_window = LimitingWindow {
        kind: limiting.kind,
        remaining_percent: limiting.remaining_percent,
        resets_at: limiting.resets_at,
    };

    let credits = snapshot.credits.map(|credits| {
        let balance = credits.balance.trim();
        let balance = if credits.unlimited {
            "∞".to_string()
        } else if !balance.is_empty()
            && balance.len() <= MAX_CREDIT_BALANCE_BYTES
            && balance.bytes().all(|byte| byte.is_ascii_digit())
        {
            balance.to_string()
        } else {
            "—".to_string()
        };
        Credits {
            has_credits: credits.has_credits,
            unlimited: credits.unlimited,
            balance,
        }
    });

    Ok(CodexUsage {
        five_hours,
        weekly,
        credits,
        limiting_window,
        fetched_at,
    })
}

fn trusted_executable(bin_root: &Path, candidate: PathBuf) -> Option<PathBuf> {
    let root = bin_root.canonicalize().ok()?;
    let candidate = candidate.canonicalize().ok()?;
    (candidate.is_file() && candidate.starts_with(root)).then_some(candidate)
}

fn executable_from_bin_root(bin_root: &Path) -> Option<PathBuf> {
    let direct = trusted_executable(bin_root, bin_root.join("codex.exe"));
    if direct.is_some() {
        return direct;
    }

    let candidates = fs::read_dir(bin_root)
        .ok()?
        .filter_map(Result::ok)
        .filter_map(|entry| {
            entry
                .file_type()
                .ok()
                .filter(|kind| kind.is_dir())
                .map(|_| entry)
        })
        .filter_map(|entry| trusted_executable(bin_root, entry.path().join("codex.exe")))
        .filter_map(|path| {
            fs::metadata(&path)
                .ok()?
                .modified()
                .ok()
                .map(|modified| (path, modified))
        })
        .collect::<Vec<_>>();
    let newest = candidates.iter().map(|(_, modified)| *modified).max()?;
    let mut newest_candidates = candidates
        .into_iter()
        .filter_map(|(path, modified)| (modified == newest).then_some(path));
    let candidate = newest_candidates.next()?;
    newest_candidates.next().is_none().then_some(candidate)
}

fn codex_executable() -> Result<PathBuf, FetchError> {
    let local = PathBuf::from(env::var_os("LOCALAPPDATA").ok_or(FetchError::Missing)?);
    let roots = [
        local.join("OpenAI/Codex/bin"),
        local.join("Programs/OpenAI/Codex/bin"),
    ];
    for root in &roots {
        if let Some(executable) = executable_from_bin_root(root) {
            return Ok(executable);
        }
    }
    // Only the known standalone launcher may resolve into Codex's package cache.
    // No PATH/current-directory fallback, recursive scan, or credential-file lookup.
    let home = env::var_os("CODEX_HOME")
        .map(PathBuf::from)
        .or_else(|| env::var_os("USERPROFILE").map(|path| PathBuf::from(path).join(".codex")));
    if let Some(home) = home {
        let package_root = home.join("packages/standalone");
        if let Some(path) = trusted_executable(&package_root, roots[1].join("codex.exe")) {
            if path.file_name().is_some_and(|name| name == "codex.exe") {
                return Ok(path);
            }
        }
    }
    if let Some(roaming) = env::var_os("APPDATA") {
        let npm = PathBuf::from(roaming).join("npm/node_modules/@openai");
        for root in [
            npm.join("codex/vendor/x86_64-pc-windows-msvc/codex"),
            npm.join(
                "codex/node_modules/@openai/codex-win32-x64/vendor/x86_64-pc-windows-msvc/codex",
            ),
        ] {
            if let Some(path) = trusted_executable(&root, root.join("codex.exe")) {
                return Ok(path);
            }
        }
    }
    store_executable().ok_or(FetchError::Missing)
}

fn store_executable() -> Option<PathBuf> {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        // Query only the documented official package identity, not arbitrary directories.
        let powershell = PathBuf::from(env::var_os("SystemRoot")?)
            .join("System32/WindowsPowerShell/v1.0/powershell.exe");
        let mut child = Command::new(powershell)
            .args(["-NoProfile", "-NonInteractive", "-Command",
                "Get-AppxPackage -Name OpenAI.Codex -ErrorAction SilentlyContinue | Select-Object -ExpandProperty InstallLocation"])
            .stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null())
            .creation_flags(0x0800_0000).spawn().ok()?;
        let deadline = Instant::now() + Duration::from_secs(3);
        loop {
            match child.try_wait() {
                Ok(Some(_)) => break,
                Ok(None) if Instant::now() < deadline => thread::sleep(Duration::from_millis(20)),
                _ => {
                    terminate_child(child);
                    return None;
                }
            }
        }
        let mut bytes = Vec::new();
        child
            .stdout
            .take()?
            .take(8193)
            .read_to_end(&mut bytes)
            .ok()?;
        if bytes.len() > 8192 {
            return None;
        }
        let windows_apps = PathBuf::from(env::var_os("ProgramFiles")?)
            .join("WindowsApps")
            .canonicalize()
            .ok()?;
        let paths = String::from_utf8(bytes).ok()?;
        for path in paths.lines().take(4) {
            let root = PathBuf::from(path.trim()).canonicalize().ok()?;
            if !root.starts_with(&windows_apps)
                || !root.file_name()?.to_str()?.starts_with("OpenAI.Codex_")
            {
                continue;
            }
            for candidate in [
                "app/resources/codex.exe",
                "resources/codex.exe",
                "app/codex.exe",
                "codex.exe",
            ] {
                if let Some(executable) = trusted_executable(&root, root.join(candidate)) {
                    return Some(executable);
                }
            }
        }
    }
    None
}

fn active_child() -> &'static Mutex<Option<Child>> {
    ACTIVE_CHILD.get_or_init(|| Mutex::new(None))
}

fn spawn_app_server() -> Result<(), FetchError> {
    let executable = codex_executable()?;
    let mut command = Command::new(executable);
    command
        .arg("app-server")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());

    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        command.creation_flags(CREATE_NO_WINDOW);
    }

    let child = command.spawn().map_err(|_| FetchError::Source)?;
    let mut active = active_child().lock().map_err(|_| FetchError::Source)?;
    if active.is_some() {
        drop(active);
        terminate_child(child);
        return Err(FetchError::Source);
    }
    *active = Some(child);
    Ok(())
}

#[cfg(test)]
fn read_bounded_rate_limits<R: Read>(reader: R) -> Result<Value, FetchError> {
    let (sender, receiver) = mpsc::sync_channel(8);
    read_messages(reader, sender);
    for message in receiver {
        let value = message?;
        if value.get("id").and_then(Value::as_u64) == Some(1) {
            return Ok(value);
        }
    }
    Err(FetchError::InvalidResponse)
}

fn terminate_child(mut child: Child) {
    let _ = child.kill();
    let deadline = Instant::now() + CHILD_REAP_TIMEOUT;
    while Instant::now() < deadline {
        match child.try_wait() {
            Ok(Some(_)) | Err(_) => return,
            Ok(None) => thread::sleep(Duration::from_millis(10)),
        }
    }
}

pub fn terminate_active_child() {
    if let Ok(mut active) = active_child().lock() {
        if let Some(child) = active.take() {
            drop(active);
            terminate_child(child);
        }
    }
}

/// A single official stdio session. The guard serializes refresh, inspection and login.
/// Only the child process owns authentication; no credential file is read here.
pub(crate) struct Client {
    stdin: std::process::ChildStdin,
    incoming: mpsc::Receiver<Result<Value, FetchError>>,
    _operation: MutexGuard<'static, ()>,
    next_id: u64,
    pending: VecDeque<Value>,
}

pub(crate) fn classify_rpc_error(error: &Value) -> FetchError {
    if error.get("code").and_then(Value::as_i64) == Some(-32601) {
        return FetchError::Unsupported;
    }
    let message = error
        .get("message")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_ascii_lowercase();
    if message.contains("unauthorized")
        || message.contains("not logged in")
        || message.contains("not authenticated")
        || message.contains("sign in")
        || message.contains("login")
        || message.contains("authentication")
        || message.contains("401")
    {
        FetchError::SignInRequired
    } else if message.contains("network")
        || message.contains("connect")
        || message.contains("dns")
        || message.contains("error sending request")
    {
        FetchError::Network
    } else {
        FetchError::Source
    }
}

fn read_messages<R: Read>(mut reader: R, sender: mpsc::SyncSender<Result<Value, FetchError>>) {
    let result = (|| {
        let mut chunk = [0_u8; 4096];
        let mut line = Vec::new();
        let mut total = 0;
        loop {
            let count = reader.read(&mut chunk).map_err(|_| FetchError::Source)?;
            if count == 0 {
                return Err(FetchError::Source);
            }
            for byte in &chunk[..count] {
                total += 1;
                if total > MAX_RESPONSE_BYTES {
                    return Err(FetchError::InvalidResponse);
                }
                if *byte == b'\n' {
                    let bytes = line.strip_suffix(b"\r").unwrap_or(&line);
                    if !bytes.is_empty() {
                        let value = serde_json::from_slice(bytes)
                            .map_err(|_| FetchError::InvalidResponse)?;
                        if sender.send(Ok(value)).is_err() {
                            return Ok(());
                        }
                    }
                    line.clear();
                } else {
                    if line.len() >= MAX_JSONL_LINE_BYTES {
                        return Err(FetchError::InvalidResponse);
                    }
                    line.push(*byte);
                }
            }
        }
    })();
    if let Err(error) = result {
        let _ = sender.send(Err(error));
    }
}

impl Client {
    pub(crate) fn connect() -> Result<Self, FetchError> {
        let operation = OPERATION.try_lock().map_err(|_| FetchError::Busy)?;
        spawn_app_server()?;
        let (stdin, stdout) = {
            let mut active = active_child().lock().map_err(|_| FetchError::Source)?;
            let child = active.as_mut().ok_or(FetchError::Source)?;
            (
                child.stdin.take().ok_or(FetchError::Source)?,
                child.stdout.take().ok_or(FetchError::Source)?,
            )
        };
        let (sender, incoming) = mpsc::sync_channel(8);
        thread::spawn(move || read_messages(stdout, sender));
        let mut client = Self {
            stdin,
            incoming,
            _operation: operation,
            next_id: 0,
            pending: VecDeque::new(),
        };
        client.request(
            "initialize",
            serde_json::json!({"clientInfo": {
                "name": "meroa", "title": "MEROA", "version": env!("CARGO_PKG_VERSION")
            }}),
        )?;
        client.send(serde_json::json!({"method":"initialized", "params":{}}))?;
        Ok(client)
    }

    fn send(&mut self, value: Value) -> Result<(), FetchError> {
        // Serialize only requests created here. Never log incoming account data or auth URLs.
        writeln!(self.stdin, "{value}").map_err(|_| FetchError::Source)?;
        self.stdin.flush().map_err(|_| FetchError::Source)
    }

    pub(crate) fn request(&mut self, method: &str, params: Value) -> Result<Value, FetchError> {
        let id = self.next_id;
        self.next_id += 1;
        self.send(serde_json::json!({"id":id, "method":method, "params":params}))?;
        let deadline = Instant::now() + RESPONSE_TIMEOUT;
        loop {
            let left = deadline.saturating_duration_since(Instant::now());
            let value = self
                .incoming
                .recv_timeout(left)
                .map_err(|_| FetchError::Timeout)??;
            if value.get("id").and_then(Value::as_u64) != Some(id) {
                if value.get("method").and_then(Value::as_str) == Some("account/login/completed") {
                    if self.pending.len() >= 8 {
                        return Err(FetchError::InvalidResponse);
                    }
                    self.pending.push_back(value);
                }
                continue;
            }
            if let Some(error) = value.get("error") {
                return Err(classify_rpc_error(error));
            }
            return value
                .get("result")
                .cloned()
                .ok_or(FetchError::InvalidResponse);
        }
    }

    pub(crate) fn account_type(&mut self) -> Result<Option<String>, FetchError> {
        let result = self.request("account/read", serde_json::json!({"refreshToken":false}))?;
        match result.get("account") {
            Some(Value::Null) => Ok(None),
            Some(account) => account
                .get("type")
                .and_then(Value::as_str)
                .map(|kind| Some(kind.to_string()))
                .ok_or(FetchError::InvalidResponse),
            None => Err(FetchError::InvalidResponse),
        }
    }

    pub(crate) fn usage(&mut self) -> Result<CodexUsage, FetchError> {
        let result = self.request("account/rateLimits/read", serde_json::json!({}))?;
        let parsed = serde_json::from_value(result).map_err(|_| FetchError::InvalidResponse)?;
        normalize_response(
            parsed,
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap_or_default()
                .as_secs() as i64,
        )
    }

    pub(crate) fn event(&mut self, timeout: Duration) -> Result<Option<Value>, FetchError> {
        if let Some(value) = self.pending.pop_front() {
            return Ok(Some(value));
        }
        match self.incoming.recv_timeout(timeout) {
            Ok(value) => value.map(Some),
            Err(mpsc::RecvTimeoutError::Timeout) => Ok(None),
            Err(_) => Err(FetchError::Source),
        }
    }
}

impl Drop for Client {
    fn drop(&mut self) {
        terminate_active_child();
    }
}

pub fn fetch_usage() -> Result<CodexUsage, FetchError> {
    let mut client = Client::connect()?;
    match client.account_type()?.as_deref() {
        Some("chatgpt") => client.usage(),
        None => Err(FetchError::SignInRequired),
        _ => Err(FetchError::OtherAuth),
    }
}

#[cfg(test)]
mod tests {
    use std::{
        fs,
        io::Cursor,
        process::{Command, Stdio},
        time::{Duration, Instant},
    };

    use super::{
        executable_from_bin_root, normalize_response, read_bounded_rate_limits,
        terminate_active_child, FetchError, RateLimitsResponse, WindowKind, MAX_JSONL_LINE_BYTES,
        MAX_RESPONSE_BYTES,
    };

    fn response(primary_used: Option<f64>, weekly_used: Option<f64>) -> RateLimitsResponse {
        let primary = primary_used.map(|used_percent| super::SourceWindow {
            used_percent,
            window_duration_mins: Some(300),
            resets_at: Some(1_800_000_000),
        });
        let secondary = weekly_used.map(|used_percent| super::SourceWindow {
            used_percent,
            window_duration_mins: Some(10_080),
            resets_at: Some(1_800_500_000),
        });
        RateLimitsResponse {
            rate_limits: Some(super::RateLimitSnapshot {
                primary,
                secondary,
                credits: Some(super::SourceCredits {
                    has_credits: true,
                    unlimited: false,
                    balance: "420".into(),
                }),
            }),
            rate_limits_by_limit_id: Default::default(),
        }
    }

    #[test]
    fn weekly_is_limiting_at_23_percent_remaining() {
        let usage = normalize_response(response(Some(26.0), Some(77.0)), 123).unwrap();
        assert_eq!(usage.five_hours.unwrap().remaining_percent, 74);
        assert_eq!(usage.weekly.unwrap().remaining_percent, 23);
        assert_eq!(usage.limiting_window.kind, WindowKind::Weekly);
        assert_eq!(usage.limiting_window.remaining_percent, 23);
    }

    #[test]
    fn five_hours_is_limiting_at_9_percent_remaining() {
        let usage = normalize_response(response(Some(91.0), Some(26.0)), 123).unwrap();
        assert_eq!(usage.limiting_window.kind, WindowKind::FiveHours);
        assert_eq!(usage.limiting_window.remaining_percent, 9);
    }

    #[test]
    fn one_missing_window_is_deterministic() {
        let usage = normalize_response(response(None, Some(26.0)), 123).unwrap();
        assert!(usage.five_hours.is_none());
        assert_eq!(usage.limiting_window.kind, WindowKind::Weekly);
        assert_eq!(usage.limiting_window.remaining_percent, 74);
    }

    #[test]
    fn no_supported_windows_is_unavailable() {
        let error = normalize_response(response(None, None), 123).unwrap_err();
        assert!(matches!(error, FetchError::Unavailable));
    }

    #[test]
    fn percentages_are_clamped_to_the_valid_range() {
        let low = normalize_response(response(Some(-12.0), None), 123).unwrap();
        let high = normalize_response(response(Some(140.0), None), 123).unwrap();
        assert_eq!(low.limiting_window.remaining_percent, 100);
        assert_eq!(high.limiting_window.remaining_percent, 0);
    }

    #[test]
    fn bounded_reader_accepts_a_normal_response() {
        let payload = b"{\"id\":0,\"result\":{}}\n{\"id\":1,\"result\":{\"rateLimits\":{}}}\n";
        let response = read_bounded_rate_limits(Cursor::new(payload)).unwrap();
        assert_eq!(
            response.get("id").and_then(serde_json::Value::as_u64),
            Some(1)
        );
    }

    #[test]
    fn bounded_reader_rejects_an_oversized_line_without_newline() {
        let payload = vec![b'x'; MAX_JSONL_LINE_BYTES + 1];
        assert!(matches!(
            read_bounded_rate_limits(Cursor::new(payload)),
            Err(FetchError::InvalidResponse)
        ));
    }

    #[test]
    fn bounded_reader_rejects_an_oversized_stream() {
        let payload = vec![b'\n'; MAX_RESPONSE_BYTES + 1];
        assert!(matches!(
            read_bounded_rate_limits(Cursor::new(payload)),
            Err(FetchError::InvalidResponse)
        ));
    }

    #[test]
    fn executable_resolution_uses_a_single_newest_known_install() {
        let root =
            std::env::temp_dir().join(format!("meroa-codex-resolution-{}", std::process::id()));
        let older = root.join("older");
        let newer = root.join("newer");
        fs::create_dir_all(&older).unwrap();
        fs::create_dir_all(&newer).unwrap();
        fs::write(older.join("codex.exe"), b"old").unwrap();
        std::thread::sleep(Duration::from_millis(20));
        fs::write(newer.join("codex.exe"), b"new").unwrap();
        let resolved = executable_from_bin_root(&root).unwrap();
        assert!(resolved.ends_with("newer\\codex.exe") || resolved.ends_with("newer/codex.exe"));
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn trusted_resolution_rejects_an_executable_outside_the_allowed_root() {
        let base = std::env::temp_dir().join(format!("meroa-path-boundary-{}", std::process::id()));
        let root = base.join("bin");
        fs::create_dir_all(&root).unwrap();
        fs::write(base.join("codex.exe"), b"outside").unwrap();
        assert!(super::trusted_executable(&root, root.join("../codex.exe")).is_none());
        fs::write(root.join("codex.exe"), b"inside").unwrap();
        assert!(super::trusted_executable(&root, root.join("codex.exe")).is_some());
        fs::remove_dir_all(base).unwrap();
    }

    #[test]
    fn protocol_errors_distinguish_unsupported_auth_and_network() {
        assert_eq!(
            super::classify_rpc_error(&serde_json::json!({"code":-32601})),
            FetchError::Unsupported
        );
        assert_eq!(
            super::classify_rpc_error(&serde_json::json!({"message":"401 Unauthorized"})),
            FetchError::SignInRequired
        );
        assert_eq!(
            super::classify_rpc_error(&serde_json::json!({"message":"error sending request"})),
            FetchError::Network
        );
    }

    #[test]
    fn terminating_without_an_active_child_is_safe() {
        terminate_active_child();
    }

    #[cfg(windows)]
    #[test]
    fn child_cleanup_kills_and_reaps_a_real_process_within_the_bound() {
        let child = Command::new("cmd")
            .args(["/C", "ping -n 30 127.0.0.1 > NUL"])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .expect("start test child");
        let started = Instant::now();

        super::terminate_child(child);

        assert!(started.elapsed() < super::CHILD_REAP_TIMEOUT);
    }

    #[test]
    #[ignore = "requires a locally installed and authenticated Codex app-server"]
    fn live_codex_source_exposes_at_least_one_supported_window() {
        let usage = super::fetch_usage().expect("read live Codex usage");
        assert!(usage.five_hours.is_some() || usage.weekly.is_some());
        assert!(usage.limiting_window.remaining_percent <= 100);
    }
}
