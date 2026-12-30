import { ProviderSelector, QuotaDial, SyncGrid } from "./components/QuotaDial";
import { useTheme, themes } from "./theme";
import { useCallback, useEffect, useLayoutEffect, useMemo, useRef, useState } from "react";
import { invoke, isTauri } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { loadAutostartState, readAutostartState, setAutostartEnabled, type AutostartState } from "./autostart";
import { DottedGauge } from "./components/DottedGauge";
import { Onboarding } from "./components/Onboarding";
import { useConnection, needsOnboarding, finishOnboarding } from "./connection";
import { Icon } from "./components/Icon";
import { MetricRow } from "./components/MetricRow";
import { QuickMenu } from "./components/QuickMenu";
import { UpdateSettings } from "./components/UpdateSettings";
import { useUpdates } from "./updates";
import { useI18n } from "./i18n/I18nProvider";
import { requestNativeQuit } from "./quit";
import { useMotion } from "./motion/MotionProvider";
import { readDotColor, saveDotColor, type DotColor } from "./preferences";
import {
  formatCredits,
  formatReset,
  readHeroSelection,
  readTrayMode,
  relativeUpdatedLabel,
  saveHeroSelection,
  saveTrayMode,
  selectedHeroMetric,
  snapshotIsStale,
  usageData,
  type HeroSelection,
  type TrayMode,
  type UsageState,
} from "./usage";

const providers = [{ id: "codex", name: "OpenAI · Codex", logo: "blossom" }];

export function App() {
  const [provider, setProvider] = useState(providers[0]);
  const [expanded, setExpanded] = useState(false);
  const [syncing, setSyncing] = useState(false);
  const { theme, changeTheme } = useTheme();
  const { language, setLanguage, t, preferenceError } = useI18n();
  const { animationsEnabled, motionEnabled, reducedMotion, setAnimationsEnabled } = useMotion();
  const [dotColor, setDotColor] = useState<DotColor>(readDotColor);
  const updates = useUpdates();
  const updateAvailable = Boolean(updates.state?.available);
  const [fromSettings, setFromSettings] = useState(false);
  const [menuOpen, setMenuOpen] = useState(false);
  const [view, setView] = useState<"home" | "settings" | "about">("home");
  const [autostartState, setAutostartState] = useState<AutostartState>("loading");
  const [isRefreshing, setIsRefreshing] = useState(false);
  const [usageState, setUsageState] = useState<UsageState>({ status: "loading" });
  const [heroSelection, setHeroSelection] = useState<HeroSelection>(readHeroSelection);
  const [trayMode, setTrayMode] = useState<TrayMode>(readTrayMode);
  const [nowSeconds, setNowSeconds] = useState(() => Date.now() / 1000);
  const [onboarding, setOnboarding] = useState(needsOnboarding);
  const [storageWarning, setStorageWarning] = useState(false);
  const connection = useConnection();
  const stageRef = useRef<HTMLElement>(null);

  const busy = syncing || isRefreshing || usageState.status === "loading";
  const closePopover = useCallback(async () => {
    setMenuOpen(false);
    setExpanded(false);
    setView("home");
    if (isTauri()) await invoke("hide_popover");
  }, []);

  const refresh = useCallback(async () => {
    if (isRefreshing) return;
    setIsRefreshing(true);
    try {
      if (isTauri()) {
        setUsageState(await invoke<UsageState>("refresh_usage"));
      }
    } catch {
      setUsageState(previous => {
        const cached = usageData(previous);
        return cached ? { status: "stale", data: cached, message: "connection.error" }
          : { status: "error", message: "connection.error" };
      });
    } finally {
      setIsRefreshing(false);
    }
  }, [isRefreshing]);

  useEffect(() => {
    const handleKeyDown = (event: KeyboardEvent) => {
      if (event.key !== "Escape" || onboarding) return;
      if (menuOpen) setMenuOpen(false);
      else if (view !== "home") setView(view === "about" && fromSettings ? "settings" : "home");
      else void closePopover();
    };
    window.addEventListener("keydown", handleKeyDown);
    return () => {
      window.removeEventListener("keydown", handleKeyDown);
    };
  }, [closePopover, menuOpen, onboarding, view, fromSettings]);

  useEffect(() => {
    if (!isTauri()) {
      setUsageState({
        status: "unavailable",
        message: "connection.nativeOnly",
      });
      return;
    }

    let active = true;
    let received = false;
    const subscription = listen<UsageState>("usage-updated", ({ payload }) => {
      received = true;
      if (active) setUsageState(payload);
    });
    void subscription.then(() => invoke<UsageState>("get_usage_state")).then(snapshot => {
      if (active && !received) setUsageState(snapshot);
    }).catch(() => {
      if (active && !received) setUsageState({status: "error", message: "connection.error"});
    });
    return () => { active = false; void subscription.then(stop => stop(), () => {}); };
  }, []);

  useEffect(() => {
    const timer = window.setInterval(() => {
      if (!document.hidden && !document.documentElement.hasAttribute("data-hidden")) setNowSeconds(Date.now() / 1000);
    }, 15_000);
    return () => window.clearInterval(timer);
  }, []);

  useEffect(() => {
    if (isTauri()) void invoke("set_tray_language", { language });
  }, [language]);

  useEffect(() => {
    if (!isTauri()) {
      setAutostartState("disabled");
      return;
    }
    let active = true;
    void loadAutostartState()
      .then((state) => {
        if (active) setAutostartState(state);
      })
      .catch(() => {
        if (active) setAutostartState("error");
      });
    return () => { active = false; };
  }, []);

  useEffect(() => {
    if (isTauri()) void invoke("set_tray_mode", { mode: trayMode });
  }, [trayMode]);

  // The inner page owns intrinsic height. Only its outer viewport interpolates.
  useLayoutEffect(() => {
    const viewport = stageRef.current?.querySelector<HTMLElement>(".viewport");
    const page = viewport?.firstElementChild;
    if (!viewport || !page) return;
    const measure = () => { viewport.style.height = page.getBoundingClientRect().height + "px"; };
    measure();
    const observer = new ResizeObserver(measure);
    observer.observe(page);
    return () => observer.disconnect();
  }, [view, onboarding]);

  const lastScreen = useRef("");
  useLayoutEffect(() => {
    const screen = onboarding ? "setup" : view + expanded;
    if (lastScreen.current && screen !== lastScreen.current && !onboarding) {
      stageRef.current?.querySelector<HTMLElement>(view === "home" ? ".expand" : ".page-header__back")
        ?.focus({ preventScroll: true });
    }
    lastScreen.current = screen;
  }, [view, expanded, onboarding]);

  useLayoutEffect(() => {
    const stage = stageRef.current;
    if (!isTauri() || !stage) return;
    let lastSize = "";
    const syncGeometry = () => {
      const width = stage.offsetWidth;
      const height = stage.offsetHeight;
      const nextSize = `${width}x${height}`;
      if (nextSize === lastSize) return;
      lastSize = nextSize;
      void invoke<number>("sync_popover_geometry", { width, height }).then((x) => {
        if (lastSize === nextSize) stage.style.setProperty("--pointer-x", `${x}px`);
      }).catch(() => { lastSize = ""; });
    };
    const observer = new ResizeObserver(syncGeometry);
    observer.observe(stage);
    syncGeometry();
    return () => observer.disconnect();
  }, []);

  useEffect(() => {
    if (!isTauri()) return;
    const onVisibility = () => document.documentElement.toggleAttribute("data-hidden", document.hidden);
    document.addEventListener("visibilitychange", onVisibility);
    onVisibility();
    const listeners = [
      listen<number>("work-height", ({ payload }) => {
        stageRef.current?.style.setProperty("--work-height", payload + "px");
      }),
      listen<boolean>("usage-sync", ({ payload }) => setSyncing(payload)),
      listen<boolean>("widget-visible", ({ payload }) => {
        document.documentElement.toggleAttribute("data-hidden", !payload);
        if (!payload) {
          setMenuOpen(false);
          setExpanded(false);
          setView("home");
        } else setNowSeconds(Date.now() / 1000);
      }),
    ];
    return () => {
      document.removeEventListener("visibilitychange", onVisibility);
      listeners.forEach(promise => void promise.then(stop => stop()));
    };
  }, []);

  useEffect(() => {
    if (!isTauri()) return;
    const subscription = listen<number>("popover-pointer", ({ payload }) => {
      stageRef.current?.style.setProperty("--pointer-x", `${payload}px`);
    });
    return () => { void subscription.then(stop => stop()); };
  }, []);

  useEffect(() => {
    if (isTauri()) void invoke("set_onboarding_active", { active: onboarding }).catch(() => setStorageWarning(true));
  }, [onboarding]);

  useEffect(() => {
    if (!isTauri()) return;
    let active = true;
    let stop: (() => void) | undefined;
    void listen("navigate-settings", () => { setView("settings"); setMenuOpen(false); })
      .then((unlisten) => { if (active) stop = unlisten; else unlisten(); });
    return () => { active = false; stop?.(); };
  }, []);

  const completeSetup = async (autostart: boolean) => {
    if (isTauri() && ((autostart && autostartState !== "enabled") || (!autostart && autostartState === "enabled"))) {
      setAutostartState(await setAutostartEnabled(autostart));
    }
    setStorageWarning(!finishOnboarding());
    setOnboarding(false);
    setExpanded(false);
    setView("home");
  };

  const data = usageData(usageState);
  const heroMetric = useMemo(
    () => selectedHeroMetric(data, heroSelection, nowSeconds, language),
    [data, heroSelection, nowSeconds, language],
  );
  const isStale = usageState.status === "stale" || (data ? snapshotIsStale(data.fetchedAt, nowSeconds) : false);
  const heroLabel = data ? t("usage.remaining") : t(`state.${usageState.status}`);
  const stateMessage = "message" in usageState ? (usageState.message.startsWith("connection.") ? t(usageState.message) : usageState.message) : undefined;
  const freshnessText = data
    ? isStale ? t("state.stale") : relativeUpdatedLabel(data.fetchedAt, language, nowSeconds)
    : t(`state.${usageState.status}`);
  const statusText = data && !isStale ? t("state.live") : t(`state.${isStale ? "stale" : usageState.status}`);
  const statusTone = data && !isStale
    ? "live"
    : isStale
      ? "stale"
      : usageState.status;
  const selectHero = (selection: HeroSelection) => {
    setHeroSelection(selection);
    saveHeroSelection(selection);
  };
  const selectTrayMode = (mode: TrayMode) => {
    setTrayMode(mode);
    saveTrayMode(mode);
  };

  const toggleAutostart = () => {
    if (!isTauri() || autostartState === "loading") return;
    setAutostartState("loading");
    void readAutostartState()
      .then((currentState) => setAutostartEnabled(currentState !== "enabled"))
      .then(setAutostartState)
      .catch(() => setAutostartState("error"));
  };

  const openView = (nextView: "settings" | "about") => {
    setFromSettings(false);
    setView(nextView);
    setMenuOpen(false);
  };

  const quitApplication = async () => {
    if (!isTauri()) return;
    try {
      await requestNativeQuit(invoke);
    } catch {
      setUsageState({ status: "error", message: t("state.quitFailed") });
    }
  };

  const minutes = data ? Math.max(0, Math.floor((nowSeconds - data.fetchedAt) / 60)) : 0;
  const age = minutes ? t("ui.ago").replace("{minutes}", String(minutes)) : t("ui.now");
  const freshness = <div role="status" className={`freshness freshness--${statusTone}`} title={stateMessage}>
    {busy ? <SyncGrid /> : <span className="freshness__dot" aria-hidden="true" />}
    <span>{busy ? t("ui.syncing") : freshnessText}{data && (busy || isStale) && ` · ${age}`}</span>
  </div>;
  const toggle = <button type="button" className="expand" aria-expanded={expanded}
    onClick={() => setExpanded(!expanded)}>
    {t(expanded ? "ui.collapse" : "ui.expand")}
    <svg aria-hidden="true" viewBox="0 0 16 16" width="14" height="14"><path d="M3 6l5 5 5-5" fill="none" stroke="currentColor" strokeWidth="1.6"/></svg>
  </button>;

  return (
    <main className={`app-stage${onboarding ? " app-stage--setup" : ""}`} ref={stageRef}>
      <section className="popover" aria-label={t("app.popoverLabel")}>
        {onboarding ? <Onboarding connection={connection} autostart={autostartState} onFinish={completeSetup} /> : <>
        <div className="viewport">
        <div className="screen-content" key={view} data-view={view}>
        {view === "home" ? <header className={expanded ? "popover__header" : "popover__header compact-header"}>
          <div className="identity">
            <div className="brand">MEROA</div>
            {expanded && <div className={`status status--${statusTone}`} aria-label={stateMessage ?? statusText}>
              <span className="status__dot" aria-hidden="true" />
              <span>{statusText}</span>
            </div>}
          </div>
          {!expanded && <ProviderSelector items={providers} selected={provider} onSelect={setProvider} />}
          <div className="header-actions">
            {expanded && <button title={t("common.refresh")}
              className="icon-button"
              type="button"
              aria-label={t("common.refresh")}
              aria-busy={isRefreshing}
              onClick={() => void refresh()}
            >
              <Icon name="refresh" className={isRefreshing && motionEnabled ? "is-spinning" : ""} />
            </button>}
            <button title={t("common.more")}
              className="icon-button"
              type="button"
              aria-label={t("common.more")}
              aria-expanded={menuOpen}
              aria-describedby={updateAvailable ? "update-notification" : undefined}
              onClick={() => setMenuOpen((open) => !open)}
            >
              <Icon name="more" />
              {updateAvailable ? <><span className="update-indicator" aria-hidden="true" /><span id="update-notification" className="visually-hidden">{t("updates.available")}</span></> : null}
            </button>
          </div>
        </header> : <header className="page-header">
          <button className="page-header__back" type="button" onClick={() => setView(view === "about" && fromSettings ? "settings" : "home")}>
            <span aria-hidden="true">←</span><span className="visually-hidden">{t("ui.back")}</span>
            <span>{t(`page.${view}.title`)}</span>
          </button>
        </header>}

        {view === "home" ? <>
        {expanded ? <div className="flow">
        <div className="hero-panel">
          <DottedGauge
            value={heroMetric.percentage}
            displayValue={heroMetric.value}
            label={data ? t(`usage.${heroMetric.label}`) : heroLabel}
            valueKind={heroMetric.label === "reset" ? "duration" : "default"}
            dotColor={dotColor}
          />
        </div>

        <div className="metrics" aria-label={t("usage.metricsLabel")}>
          <MetricRow
            icon="clock"
            label={t("usage.fiveHours")}
            value={data?.fiveHours ? `${data.fiveHours.remainingPercent}%` : "—"}
            selected={heroSelection === "fiveHours"}
            onSelect={() => selectHero("fiveHours")}
          />
          <MetricRow
            icon="calendar"
            label={t("usage.weekly")}
            value={data?.weekly ? `${data.weekly.remainingPercent}%` : "—"}
            selected={heroSelection === "weekly"}
            onSelect={() => selectHero("weekly")}
          />
          <MetricRow
            icon="cursor"
            label={t("usage.credits")}
            value={formatCredits(data?.credits ?? null)}
            selected={heroSelection === "credits"}
            onSelect={() => selectHero("credits")}
          />
          <MetricRow
            icon="reset"
            label={t("usage.reset")}
            value={formatReset(data?.limitingWindow.resetsAt ?? null, nowSeconds, language)}
            selected={heroSelection === "reset"}
            onSelect={() => selectHero("reset")}
          />
        </div>

        </div> : <QuotaDial key={provider.id} provider={provider}
          short={data?.fiveHours ? { label: t("menu.tray.fiveHours"), remaining: data.fiveHours.remainingPercent } : undefined}
          long={data?.weekly ? { label: t("menu.tray.weekly"), remaining: data.weekly.remainingPercent } : undefined}
          message={stateMessage ?? statusText} />}
        {!expanded && data && <div className="remaining-caption">{t("ui.remaining")}</div>}
        {!expanded && toggle}
        <footer className="popover__footer">
          {freshness}
          {expanded && toggle}
          {!data && !busy && <button type="button" className="connection-link" onClick={() => setOnboarding(true)}>{t("onboarding.resolve")}</button>}
        </footer>
        </> : view === "settings" ? <section className="page-view settings-view" aria-label={t("page.settings.title")}>
          <div className="page-section">
            <div className="page-section__label">Provider</div>
            <div className="settings-row"><span>OpenAI · Codex</span>
              <button type="button" className="settings-row__value" onClick={() => setOnboarding(true)}>{t("ui.manage")} ›</button>
            </div>
            <p className="settings-note">{stateMessage ?? (busy ? t("ui.syncing") : data && !isStale ? t("connection.connected") : statusText)}</p>
          </div>
          <div className="page-section">
            <div className="page-section__label">{t("ui.appearance")}</div>
            <div className="settings-row">
              <span id="theme-label">{t("ui.theme")}</span>
              <div className="themes" role="group" aria-labelledby="theme-label">
                <i style={{transform: `translateX(${themes.indexOf(theme) * 100}%)`}} />
                {themes.map(option => <button key={option} type="button" aria-pressed={option === theme}
                  onClick={() => { if (!changeTheme(option)) setStorageWarning(true); }}>{t(`ui.${option}`)}</button>)}
              </div>
            </div>
            <div className="settings-row">
              <label htmlFor="dot-color">{t("page.settings.dotColor")}</label>
              <select id="dot-color" className="settings-row__value settings-row__select" value={dotColor} onChange={(event) => {
                const color = event.target.value as DotColor;
                setDotColor(color);
                saveDotColor(color);
              }}>
                {(["black", "white", "green"] as const).map((color) => <option key={color} value={color}>{t(`page.settings.dotColors.${color}`)}</option>)}
              </select>
            </div>
            <div className="settings-row">
              <span id="animations-label">{t("page.settings.animations")}</span>
              <button type="button" className="settings-row__value settings-switch" role="switch" aria-labelledby="animations-label" aria-checked={animationsEnabled} aria-describedby={reducedMotion ? "reduced-motion-note" : undefined} onClick={() => setAnimationsEnabled(!animationsEnabled)}>
                <span className="settings-switch__track" aria-hidden="true"><span className="settings-switch__thumb" /></span>
                {t(animationsEnabled ? "common.on" : "common.off")}
              </button>
            </div>
            {reducedMotion ? <p id="reduced-motion-note" className="settings-note">{t("page.settings.reducedMotion")}</p> : null}
          </div>
          <div className="page-section">
            <div className="page-section__label">{t("page.settings.general")}</div>
            <div className="settings-row"><span>{t("page.settings.language")}</span><button type="button" className="settings-row__value" onClick={() => setLanguage(language === "it" ? "en" : "it")}>{language === "it" ? t("page.settings.italian") : t("page.settings.english")} <span aria-hidden="true">›</span></button></div>
            <div className="settings-row"><span>{t("page.settings.autostart")}</span><button type="button" className="settings-row__value settings-row__value--muted" aria-pressed={autostartState === "enabled"} disabled={autostartState === "loading"} onClick={toggleAutostart}>{t(`page.settings.autostartState.${autostartState}`)}</button></div>
            <div className="settings-row"><span>{t("page.settings.storage")}</span><span className="settings-row__value settings-row__value--muted">{t("page.settings.deviceOnly")}</span></div>
          </div>
          <div className="page-section">
            <div className="page-section__label">System Tray</div>
            <div className="settings-row">
              <label htmlFor="tray-mode">{t("page.settings.trayValue")}</label>
              <select id="tray-mode" className="settings-row__value settings-row__select" value={trayMode}
                onChange={event => selectTrayMode(event.target.value as TrayMode)}>
                {(["auto", "fiveHours", "weekly"] as const).map(mode =>
                  <option key={mode} value={mode}>{t(`menu.tray.${mode}`)}</option>)}
              </select>
            </div>
            <div className="settings-row"><span>{t("page.settings.refresh")}</span><span className="settings-row__value settings-row__value--muted">{t("page.settings.everyFiveMinutes")}</span></div>
          </div>
          <UpdateSettings state={updates.state} unavailable={updates.unavailable} onCheck={updates.checkNow} onAutomaticChange={updates.setAutomaticChecks} />
          <div className="page-section">
            <div className="page-section__label">{t("page.about.title")}</div>
            <button type="button" className="settings-row__value info-link" onClick={() => { setFromSettings(true); setView("about"); }}>
              MEROA {updates.state?.currentVersion} · {t("ui.licenses")} ›
            </button>
          </div>
        </section> : <section className="page-view about-view" aria-label={t("page.about.title")}>
          <div className="about-view__brand">MEROA</div>
          <div className="about-view__version">{t("page.about.currentVersion")} {updates.state?.currentVersion}</div>
          <p className="about-view__tagline">{t("page.about.tagline")}</p>
          <div className="about-view__local"><span className="status__dot" aria-hidden="true" />{t("page.about.localFirst")}</div>
          <p>github.com/bettomich/meroa</p>
          <h3>{t("ui.licenses")}</h3>
          <p>Space Grotesk · Doto — SIL OFL 1.1<br/>React · Tauri — MIT<br/>Blossom © OpenAI</p>
          <p>legal/THIRD_PARTY_NOTICES.md<br/>legal/FONT_LICENSES.md</p>
          <div className="about-view__muted">{t("page.about.noCloud")}</div>
        </section>}
        </div>

        </div>
        {storageWarning || preferenceError ? <p className="settings-note" role="alert">{t("onboarding.storageError")}</p> : null}
        <QuickMenu open={menuOpen} onClose={() => setMenuOpen(false)} onNavigate={openView} onQuit={quitApplication} trayMode={trayMode} onTrayModeChange={selectTrayMode} updateAvailable={updateAvailable} />
        </>}
      </section>
      <span className="popover-pointer" aria-hidden="true" />
    </main>
  );
}
