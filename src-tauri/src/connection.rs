use crate::codex_usage::{Client, CodexUsage, FetchError};
use serde::Serialize;
use serde_json::{json, Value};
use std::{
    sync::{
        atomic::{AtomicBool, Ordering},
        Mutex,
    },
    time::{Duration, Instant},
};
use tauri::{AppHandle, Emitter, Manager};

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConnectionState {
    pub status: String,
    pub authenticated: bool,
    pub verified: bool,
}

impl Default for ConnectionState {
    fn default() -> Self {
        Self {
            status: "idle".into(),
            authenticated: false,
            verified: false,
        }
    }
}

#[derive(Default)]
pub struct ConnectionStore {
    state: Mutex<ConnectionState>,
    pub busy: AtomicBool,
    cancelled: AtomicBool,
    browser_url: Mutex<Option<String>>,
}

fn publish(app: &AppHandle, status: &str, authenticated: bool) -> ConnectionState {
    let state = ConnectionState {
        status: status.into(),
        authenticated,
        verified: status == "connected",
    };
    if let Ok(mut stored) = app.state::<ConnectionStore>().state.lock() {
        *stored = state.clone();
    }
    let _ = app.emit("connection-updated", &state);
    state
}

fn error_status(error: &FetchError) -> &'static str {
    match error {
        FetchError::Missing => "missing",
        FetchError::SignInRequired => "signInRequired",
        FetchError::OtherAuth => "otherAuth",
        FetchError::Unavailable => "noUsage",
        FetchError::Timeout => "timeout",
        FetchError::Unsupported => "unsupported",
        FetchError::Network => "network",
        FetchError::InvalidResponse => "invalidResponse",
        FetchError::Busy => "busy",
        FetchError::Source => "error",
    }
}

pub(crate) fn valid_auth_url(url: &str) -> bool {
    if url.len() > 8192 || url.bytes().any(|byte| byte.is_ascii_control()) {
        return false;
    }
    let Ok(url) = reqwest::Url::parse(url) else {
        return false;
    };
    url.scheme() == "https"
        && url.username().is_empty()
        && url.password().is_none()
        && url.port().is_none()
        && matches!(url.host_str(), Some("auth.openai.com" | "chatgpt.com"))
}

fn open_browser(url: &str) -> Result<(), ()> {
    #[cfg(windows)]
    {
        use std::os::windows::ffi::OsStrExt;
        #[link(name = "shell32")]
        extern "system" {
            fn ShellExecuteW(
                window: *mut std::ffi::c_void,
                operation: *const u16,
                file: *const u16,
                parameters: *const u16,
                directory: *const u16,
                show: i32,
            ) -> isize;
        }
        let operation: Vec<u16> = std::ffi::OsStr::new("open")
            .encode_wide()
            .chain(Some(0))
            .collect();
        let url: Vec<u16> = std::ffi::OsStr::new(url)
            .encode_wide()
            .chain(Some(0))
            .collect();
        // Windows shell opens only an allowlisted HTTPS URL, never a shell command.
        let result = unsafe {
            ShellExecuteW(
                std::ptr::null_mut(),
                operation.as_ptr(),
                url.as_ptr(),
                std::ptr::null(),
                std::ptr::null(),
                1,
            )
        };
        if result > 32 {
            Ok(())
        } else {
            Err(())
        }
    }
    #[cfg(not(windows))]
    {
        let _ = url;
        Err(())
    }
}

#[tauri::command]
pub fn get_connection_state(app: AppHandle) -> ConnectionState {
    app.state::<ConnectionStore>()
        .state
        .lock()
        .map(|s| s.clone())
        .unwrap_or_default()
}

#[tauri::command]
pub fn cancel_chatgpt_login(app: AppHandle) {
    app.state::<ConnectionStore>()
        .cancelled
        .store(true, Ordering::Release);
}

#[tauri::command]
pub fn reopen_chatgpt_login(app: AppHandle) -> Result<(), String> {
    let store = app.state::<ConnectionStore>();
    let url = store
        .browser_url
        .lock()
        .map_err(|_| "connection.browserError")?;
    let url = url
        .as_deref()
        .filter(|url| valid_auth_url(url))
        .ok_or("connection.browserError")?;
    open_browser(url).map_err(|_| "connection.browserError".into())
}

#[tauri::command]
pub fn open_codex_setup() -> Result<(), String> {
    // No remote script download/execution and no installation or credential mutation.
    open_browser("https://learn.chatgpt.com/docs/app/windows")
        .map_err(|_| "connection.browserError".into())
}

fn inspect(app: &AppHandle, login: bool) -> Result<ConnectionState, FetchError> {
    let store = app.state::<ConnectionStore>();
    // A startup refresh may already own the provider. Wait within a bounded interval.
    let deadline = Instant::now() + Duration::from_secs(24);
    let mut client = loop {
        if store.cancelled.load(Ordering::Acquire) {
            return Ok(publish(app, "cancelled", false));
        }
        match Client::connect() {
            Err(FetchError::Busy) if Instant::now() < deadline => {
                std::thread::sleep(Duration::from_millis(100))
            }
            result => break result?,
        }
    };
    let outcome = drive_connection(
        &mut client,
        login,
        &store.cancelled,
        |url| {
            if let Ok(mut saved) = store.browser_url.lock() {
                *saved = Some(url.into());
            }
            open_browser(url).is_ok()
        },
        |status, authenticated| {
            publish(app, status, authenticated);
        },
    )?;
    if let Some(data) = outcome.data {
        crate::publish_usage_status(app, crate::UsageStatus::Available { data });
    } else if !matches!(outcome.status, "cancelled" | "timeout") {
        crate::publish_usage_status(
            app,
            crate::UsageStatus::Unavailable {
                message: format!("connection.{}", outcome.status),
            },
        );
    }
    Ok(publish(app, outcome.status, outcome.authenticated))
}

trait LoginClient {
    fn account(&mut self) -> Result<Option<String>, FetchError>;
    fn call(&mut self, method: &str, params: Value) -> Result<Value, FetchError>;
    fn read_usage(&mut self) -> Result<CodexUsage, FetchError>;
    fn next_event(&mut self) -> Result<Option<Value>, FetchError>;
}
impl LoginClient for Client {
    fn account(&mut self) -> Result<Option<String>, FetchError> {
        self.account_type()
    }
    fn call(&mut self, method: &str, params: Value) -> Result<Value, FetchError> {
        self.request(method, params)
    }
    fn read_usage(&mut self) -> Result<CodexUsage, FetchError> {
        self.usage()
    }
    fn next_event(&mut self) -> Result<Option<Value>, FetchError> {
        self.event(Duration::from_millis(150))
    }
}
struct Outcome {
    status: &'static str,
    authenticated: bool,
    data: Option<CodexUsage>,
}
fn usage_outcome(result: Result<CodexUsage, FetchError>) -> Outcome {
    match result {
        Ok(data) => Outcome {
            status: "connected",
            authenticated: true,
            data: Some(data),
        },
        Err(error) => Outcome {
            status: error_status(&error),
            authenticated: !matches!(error, FetchError::SignInRequired),
            data: None,
        },
    }
}

// The same state machine is exercised by scripted providers in tests. No cached usage enters it.
fn drive_connection(
    client: &mut impl LoginClient,
    login: bool,
    cancelled: &AtomicBool,
    mut open: impl FnMut(&str) -> bool,
    mut notify: impl FnMut(&str, bool),
) -> Result<Outcome, FetchError> {
    let mut kind = match client.account() {
        Err(FetchError::SignInRequired) if login => None,
        result => result?,
    };
    if cancelled.load(Ordering::Acquire) {
        return Ok(Outcome {
            status: "cancelled",
            authenticated: false,
            data: None,
        });
    }
    if login && kind.as_deref() == Some("chatgpt") {
        match client.read_usage() {
            Err(FetchError::SignInRequired) => kind = None,
            result => return Ok(usage_outcome(result)),
        }
    }
    // Never replace a different auth mode or switch an already usable account implicitly.
    if let Some(kind) = kind.as_deref() {
        if kind != "chatgpt" {
            return Err(FetchError::OtherAuth);
        }
    } else if !login {
        return Err(FetchError::SignInRequired);
    } else {
        let result = client.call("account/login/start", json!({"type":"chatgpt"}))?;
        let id = result
            .get("loginId")
            .and_then(Value::as_str)
            .filter(|id| !id.is_empty() && id.len() <= 128)
            .ok_or(FetchError::InvalidResponse)?
            .to_string();
        let Some(url) = result
            .get("authUrl")
            .and_then(Value::as_str)
            .filter(|url| valid_auth_url(url))
        else {
            let _ = client.call("account/login/cancel", json!({"loginId":id}));
            return Err(FetchError::InvalidResponse);
        };
        if !cancelled.load(Ordering::Acquire) {
            let opened = open(url);
            notify(if opened { "waiting" } else { "browserError" }, false);
        }
        let expires = Instant::now() + Duration::from_secs(10 * 60);
        loop {
            if cancelled.load(Ordering::Acquire) || Instant::now() >= expires {
                let _ = client.call("account/login/cancel", json!({"loginId":id}));
                return Ok(Outcome {
                    status: if cancelled.load(Ordering::Acquire) {
                        "cancelled"
                    } else {
                        "timeout"
                    },
                    authenticated: false,
                    data: None,
                });
            }
            if let Some(event) = client.next_event()? {
                if event.get("method").and_then(Value::as_str) == Some("account/login/completed")
                    && event.pointer("/params/loginId").and_then(Value::as_str) == Some(id.as_str())
                {
                    if event.pointer("/params/success").and_then(Value::as_bool) != Some(true) {
                        return Err(FetchError::SignInRequired);
                    }
                    break;
                }
            }
        }
        if client.account()?.as_deref() != Some("chatgpt") {
            return Err(FetchError::SignInRequired);
        }
    }
    if cancelled.load(Ordering::Acquire) {
        return Ok(Outcome {
            status: "cancelled",
            authenticated: false,
            data: None,
        });
    }
    notify("verifying", true);
    Ok(usage_outcome(client.read_usage()))
}

async fn run(app: AppHandle, login: bool) -> ConnectionState {
    let store = app.state::<ConnectionStore>();
    if store.busy.swap(true, Ordering::AcqRel) {
        return get_connection_state(app.clone());
    }
    store.cancelled.store(false, Ordering::Release);
    publish(&app, "checking", false);
    let app_for_task = app.clone();
    let result = tauri::async_runtime::spawn_blocking(move || inspect(&app_for_task, login)).await;
    let state = match result {
        Ok(Ok(state)) => state,
        Ok(Err(error)) => {
            if !matches!(error, FetchError::Busy) {
                crate::publish_usage_status(
                    &app,
                    crate::UsageStatus::Unavailable {
                        message: error.message().into(),
                    },
                );
            }
            publish(&app, error_status(&error), false)
        }
        Err(_) => publish(&app, "error", false),
    };
    if let Ok(mut url) = store.browser_url.lock() {
        *url = None;
    }
    store.busy.store(false, Ordering::Release);
    state
}

#[tauri::command]
pub async fn check_connection(app: AppHandle) -> ConnectionState {
    run(app, false).await
}

#[tauri::command]
pub async fn start_chatgpt_login(app: AppHandle) -> ConnectionState {
    run(app, true).await
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn browser_urls_are_https_official_and_cannot_inject_another_origin() {
        for url in [
            "https://auth.openai.com/authorize?state=abc",
            "https://chatgpt.com/oauth/authorize",
        ] {
            assert!(valid_auth_url(url));
        }
        for url in [
            "http://auth.openai.com/",
            "https://auth.openai.com.evil.test/",
            "https://evil.test/",
            "https://user@auth.openai.com/",
            "https://auth.openai.com:8443/",
            "file:///C:/app.exe",
            "javascript:alert(1)",
        ] {
            assert!(!valid_auth_url(url));
        }
    }
    #[test]
    fn error_states_never_claim_a_verified_connection() {
        for error in [
            FetchError::Missing,
            FetchError::Unavailable,
            FetchError::Network,
            FetchError::SignInRequired,
            FetchError::OtherAuth,
            FetchError::Unsupported,
            FetchError::Timeout,
        ] {
            assert_ne!(error_status(&error), "connected");
        }
        assert!(!ConnectionState::default().verified);
    }

    struct Script {
        accounts: std::collections::VecDeque<Option<String>>,
        usage: std::collections::VecDeque<Result<CodexUsage, FetchError>>,
        events: std::collections::VecDeque<Value>,
        calls: Vec<(String, Value)>,
        url: String,
        account_error: Option<FetchError>,
    }
    impl Script {
        fn new(accounts: Vec<Option<&str>>, usage: Vec<Result<CodexUsage, FetchError>>) -> Self {
            Self { accounts: accounts.into_iter().map(|s| s.map(str::to_string)).collect(),
                usage: usage.into(), calls: vec![], url:"https://auth.openai.com/authorize?state=test".into(), account_error:None,
                events: vec![json!({"method":"account/login/completed","params":{"loginId":"other","success":true}}),
                    json!({"method":"account/login/completed","params":{"loginId":"test","success":true}})].into() }
        }
    }
    impl LoginClient for Script {
        fn account(&mut self) -> Result<Option<String>, FetchError> {
            if let Some(error) = self.account_error.take() {
                return Err(error);
            }
            self.accounts.pop_front().ok_or(FetchError::Source)
        }
        fn call(&mut self, method: &str, params: Value) -> Result<Value, FetchError> {
            self.calls.push((method.into(), params));
            Ok(json!({"loginId":"test","authUrl":self.url}))
        }
        fn read_usage(&mut self) -> Result<CodexUsage, FetchError> {
            self.usage.pop_front().unwrap_or(Err(FetchError::Source))
        }
        fn next_event(&mut self) -> Result<Option<Value>, FetchError> {
            self.events.pop_front().map(Some).ok_or(FetchError::Source)
        }
    }
    fn usage() -> CodexUsage {
        serde_json::from_value(json!({"fiveHours":null,"weekly":null,"credits":null,
            "limitingWindow":{"kind":"weekly","remainingPercent":20,"resetsAt":null},"fetchedAt":123})).unwrap()
    }
    #[test]
    fn managed_login_requires_matching_completion_and_fresh_usage() {
        let mut script = Script::new(vec![None, Some("chatgpt")], vec![Ok(usage())]);
        let mut states = vec![];
        let result = drive_connection(
            &mut script,
            true,
            &AtomicBool::new(false),
            |_| true,
            |s, a| states.push((s.to_string(), a)),
        )
        .unwrap();
        assert_eq!(result.status, "connected");
        assert_eq!(result.data.unwrap().fetched_at, 123);
        assert_eq!(
            states,
            vec![("waiting".into(), false), ("verifying".into(), true)]
        );
        assert_eq!(
            script.calls,
            vec![("account/login/start".into(), json!({"type":"chatgpt"}))]
        );
    }
    #[test]
    fn existing_session_is_reused_and_other_auth_is_never_replaced() {
        let mut script = Script::new(vec![Some("chatgpt")], vec![Ok(usage())]);
        assert_eq!(
            drive_connection(
                &mut script,
                true,
                &AtomicBool::new(false),
                |_| panic!("no browser"),
                |_, _| {}
            )
            .unwrap()
            .status,
            "connected"
        );
        assert!(script.calls.is_empty());
        let mut script = Script::new(vec![Some("apiKey")], vec![]);
        assert!(matches!(
            drive_connection(
                &mut script,
                true,
                &AtomicBool::new(false),
                |_| panic!("no browser"),
                |_, _| {}
            ),
            Err(FetchError::OtherAuth)
        ));
        assert!(script.calls.is_empty());
    }
    #[test]
    fn authenticated_without_usage_or_network_is_not_verified() {
        for (error, status) in [
            (FetchError::Unavailable, "noUsage"),
            (FetchError::Network, "network"),
            (FetchError::SignInRequired, "signInRequired"),
        ] {
            let mut script = Script::new(vec![Some("chatgpt")], vec![Err(error)]);
            let result = drive_connection(
                &mut script,
                false,
                &AtomicBool::new(false),
                |_| panic!("no browser"),
                |_, _| {},
            )
            .unwrap();
            assert_eq!(result.status, status);
            assert!(result.data.is_none());
            assert_eq!(result.authenticated, status != "signInRequired");
        }
    }
    #[test]
    fn expired_session_can_reauthenticate_after_explicit_login() {
        let mut script = Script::new(
            vec![Some("chatgpt"), Some("chatgpt")],
            vec![Err(FetchError::SignInRequired), Ok(usage())],
        );
        assert_eq!(
            drive_connection(
                &mut script,
                true,
                &AtomicBool::new(false),
                |_| true,
                |_, _| {}
            )
            .unwrap()
            .status,
            "connected"
        );
        assert_eq!(script.calls[0].0, "account/login/start");
    }

    #[test]
    fn account_read_auth_failure_still_allows_explicit_managed_login() {
        let mut script = Script::new(vec![Some("chatgpt")], vec![Ok(usage())]);
        script.account_error = Some(FetchError::SignInRequired);
        assert_eq!(
            drive_connection(
                &mut script,
                true,
                &AtomicBool::new(false),
                |_| true,
                |_, _| {}
            )
            .unwrap()
            .status,
            "connected"
        );
    }
    #[test]
    fn cancel_uses_login_cancel_without_logging_out() {
        let cancelled = AtomicBool::new(false);
        let mut script = Script::new(vec![None], vec![]);
        let result = drive_connection(
            &mut script,
            true,
            &cancelled,
            |_| {
                cancelled.store(true, Ordering::Release);
                true
            },
            |_, _| {},
        )
        .unwrap();
        assert_eq!(result.status, "cancelled");
        assert_eq!(
            script.calls[1],
            ("account/login/cancel".into(), json!({"loginId":"test"}))
        );
        assert_eq!(script.calls.len(), 2);
    }
    #[test]
    fn unsafe_url_cancels_pending_login_before_opening_browser() {
        let mut script = Script::new(vec![None], vec![]);
        script.url = "https://evil.test/".into();
        assert!(matches!(
            drive_connection(
                &mut script,
                true,
                &AtomicBool::new(false),
                |_| panic!("must not open"),
                |_, _| {}
            ),
            Err(FetchError::InvalidResponse)
        ));
        assert_eq!(script.calls[1].0, "account/login/cancel");
    }
}
