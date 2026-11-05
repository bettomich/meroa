import { useEffect, useRef, useState } from "react";
import { useI18n } from "../i18n/I18nProvider";
import type { useConnection } from "../connection";
import type { AutostartState } from "../autostart";

interface Props {
  connection: ReturnType<typeof useConnection>;
  autostart: AutostartState;
  onFinish: (autostart: boolean) => Promise<void>;
}

export function Onboarding({ connection, autostart, onFinish }: Props) {
  const { language, setLanguage, t, preferenceError } = useI18n();
  const [step, setStep] = useState(0);
  const [startWithWindows, setStartWithWindows] = useState(autostart === "enabled");
  const [saving, setSaving] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [leaving, setLeaving] = useState(false);
  const heading = useRef<HTMLHeadingElement>(null);
  const checked = useRef(false);
  useEffect(() => { heading.current?.focus(); }, [step]);
  useEffect(() => {
    if (step === 2) setStartWithWindows(autostart === "enabled");
  }, [autostart, step]);
  useEffect(() => {
    if (step === 1 && !checked.current) { checked.current = true; void connection.check(); }
  }, [step, connection]);
  useEffect(() => {
    if (leaving && !connection.working) { setLeaving(false); setStep(2); }
  }, [leaving, connection.working]);
  const later = async () => {
    setError(null);
    if (connection.working) {
      setLeaving(true);
      try { await connection.cancel(); } catch { setLeaving(false); setError("connection.error"); }
    } else setStep(2);
  };
  const action = async (run: () => Promise<unknown>) => {
    setError(null);
    try { await run(); } catch { setError("connection.browserError"); }
  };
  const finish = async () => {
    setSaving(true); setError(null);
    try { await onFinish(startWithWindows); }
    catch { setError("onboarding.saveError"); }
    finally { setSaving(false); }
  };
  const status = connection.state.status;
  const pendingLogin = status === "waiting" || (status === "browserError" && connection.working);
  const languageControl = <div className="setup-language">
    <label htmlFor="setup-language">{t("page.settings.language")}</label>
    <select id="setup-language" value={language} onChange={(event) => setLanguage(event.target.value === "it" ? "it" : "en")}>
      <option value="it">{t("page.settings.italian")}</option><option value="en">{t("page.settings.english")}</option>
    </select>
  </div>;
  return <section className="setup" aria-labelledby="setup-heading">
    <header className="setup-header"><span className="brand">MEROA</span><span className="setup-progress" aria-label={`${t("onboarding.step")} ${step + 1} / 3`}>
      {[0, 1, 2].map((index) => <span key={index} className={index <= step ? "is-active" : ""} aria-hidden="true" />)}
    </span></header>
    <div className="setup-body">
      <p className="setup-eyebrow">{t("onboarding.step")} {step + 1} / 3</p>
      <h1 id="setup-heading" ref={heading} tabIndex={-1}>{t(`onboarding.title${step}`)}</h1>
      {step === 0 ? <>
        <p>{t("onboarding.welcome")}</p>
        <p className="setup-note">{t("onboarding.privacy")}</p>
        {languageControl}
      </> : step === 1 ? <>
        <p>{t("onboarding.connectDescription")}</p>
        <div className={`setup-status${connection.state.verified ? " setup-status--success" : ""}`} role="status" aria-live="polite" aria-atomic="true" aria-busy={connection.working && !pendingLogin}>
          <span className="setup-status__dot" aria-hidden="true" />
          <p>{t(`connection.${status}`)}</p>
        </div>
        {status === "missing" || status === "unsupported" ? <>
          <ol className="setup-instructions">
            <li>{t("onboarding.install1")}</li><li>{t("onboarding.install2")}</li><li>{t("onboarding.install3")}</li>
          </ol>
          <button type="button" className="setup-secondary" onClick={() => void action(connection.openSetup)}>{t("onboarding.openGuide")}</button>
          <p className="setup-note">{t("onboarding.installLimitation")}</p>
        </> : null}
        {status === "signInRequired" || status === "cancelled" ? <>
          <p className="setup-note">{t("onboarding.managedLogin")}</p>
          <button type="button" className="setup-primary" disabled={connection.working} onClick={() => void connection.login()}>{t("onboarding.signIn")}</button>
        </> : null}
        {pendingLogin ? <div className="setup-actions">
          <button type="button" className="setup-secondary" onClick={() => void action(connection.reopen)}>{t("onboarding.reopen")}</button>
          <button type="button" className="setup-secondary" disabled={leaving} onClick={() => void action(connection.cancel)}>{t("onboarding.cancel")}</button>
        </div> : null}
        {!connection.working && !connection.state.verified ? <button type="button" className="setup-secondary" onClick={() => void connection.check()}>{t("onboarding.retry")}</button> : null}
        {status === "otherAuth" ? <p className="setup-note">{t("onboarding.otherAuthHelp")}</p> : null}
      </> : <>
        <p>{t("onboarding.preferencesDescription")}</p>
        {languageControl}
        <label className="setup-autostart"><input type="checkbox" checked={startWithWindows} disabled={saving || autostart === "loading"} onChange={(event) => setStartWithWindows(event.target.checked)} /><span>{t("page.settings.autostart")}</span></label>
        {autostart === "error" ? <p className="setup-note">{t("onboarding.autostartError")}</p> : null}
        <p className="setup-tray">{t("onboarding.trayHelp")}</p>
        {!connection.state.verified ? <p className="setup-note">{t("onboarding.laterHelp")}</p> : null}
      </>}
      {preferenceError ? <p className="setup-error" role="alert">{t("onboarding.storageError")}</p> : null}
      {error ? <p className="setup-error" role="alert">{t(error)}</p> : null}
    </div>
    <footer className="setup-footer">
      {step < 2 ? <button className="setup-secondary" type="button" disabled={leaving} onClick={() => void later()}>{t(leaving ? "onboarding.cancelling" : "onboarding.later")}</button>
        : <button className="setup-secondary" type="button" disabled={saving} onClick={() => { checked.current = false; setStep(1); }}>{t("onboarding.back")}</button>}
      {step === 0 ? <button className="setup-primary" type="button" onClick={() => setStep(1)}>{t("onboarding.continue")}</button>
        : step === 1 ? <button className="setup-primary" type="button" disabled={!connection.state.verified || connection.working} onClick={() => setStep(2)}>{t("onboarding.continue")}</button>
        : <button className="setup-primary" type="button" disabled={saving || autostart === "loading"} onClick={() => void finish()}>{t(saving ? "onboarding.saving" : "onboarding.finish")}</button>}
    </footer>
  </section>;
}
