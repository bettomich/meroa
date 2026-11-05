import { useEffect, useRef, useState } from "react";
import { invoke, isTauri } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";

export interface ConnectionState { status: string; authenticated: boolean; verified: boolean }
export const ONBOARDING_KEY = "meroa.onboarding.v1";

export function needsOnboarding(): boolean {
  try {
    if (window.localStorage.getItem(ONBOARDING_KEY) === "done") return false;
    // Existing installations keep their preferences and can open setup in Settings.
    return !["meroa.autostart-choice.v1", "meroa.hero-selection.v1", "meroa.tray-mode.v1"]
      .some((key) => window.localStorage.getItem(key) !== null);
  } catch { return true; }
}

export function finishOnboarding(): boolean {
  try { window.localStorage.setItem(ONBOARDING_KEY, "done"); return true; }
  catch { return false; }
}

export function useConnection() {
  const [state, setState] = useState<ConnectionState>({ status: "idle", authenticated: false, verified: false });
  const [working, setWorking] = useState(false);
  const inProgress = useRef(false);
  useEffect(() => {
    if (!isTauri()) return;
    let active = true;
    let stop: (() => void) | undefined;
    void listen<ConnectionState>("connection-updated", ({ payload }) => { if (active) setState(payload); })
      .then((unlisten) => {
        if (!active) { unlisten(); return; }
        stop = unlisten;
        return invoke<ConnectionState>("get_connection_state").then((value) => { if (active && !inProgress.current) setState(value); });
      }).catch(() => { if (active) setState({ status: "error", authenticated: false, verified: false }); });
    return () => { active = false; stop?.(); };
  }, []);
  const run = async (command: "check_connection" | "start_chatgpt_login") => {
    if (inProgress.current) return;
    if (!isTauri()) { setState({ status: "nativeOnly", authenticated: false, verified: false }); return; }
    inProgress.current = true;
    setWorking(true);
    setState({ status: "checking", authenticated: false, verified: false });
    try { setState(await invoke<ConnectionState>(command)); }
    catch { setState({ status: "error", authenticated: false, verified: false }); }
    finally { inProgress.current = false; setWorking(false); }
  };
  return { state, working, check: () => run("check_connection"), login: () => run("start_chatgpt_login"),
    cancel: () => invoke("cancel_chatgpt_login"), reopen: () => invoke("reopen_chatgpt_login"),
    openSetup: () => invoke("open_codex_setup") };
}
