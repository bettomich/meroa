import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import test from "node:test";

const root = new URL("../", import.meta.url);

async function readJson(path) {
  return JSON.parse(await readFile(new URL(path, root), "utf8"));
}

function keys(value, prefix = "") {
  return Object.entries(value).flatMap(([key, child]) => {
    const path = prefix ? `${prefix}.${key}` : key;
    return child && typeof child === "object" ? keys(child, path) : [path];
  });
}

test("English and Italian expose identical translation keys", async () => {
  const [en, it] = await Promise.all([
    readJson("src/locales/en.json"),
    readJson("src/locales/it.json"),
  ]);
  assert.deepEqual(keys(it).sort(), keys(en).sort());
});

test("the single NSIS installer includes matching IT/EN messages without unresolved product placeholders", async () => {
  const config = await readJson("src-tauri/tauri.conf.json");
  const nsis = config.bundle.windows.nsis;
  assert.deepEqual(nsis.languages, ["English", "Italian"]);
  assert.equal(nsis.displayLanguageSelector, true);
  const files = await Promise.all(["English", "Italian"].map((language) =>
    readFile(new URL(`src-tauri/${nsis.customLanguageFiles[language]}`, root), "utf8")));
  const messageKeys = (text) => [...text.matchAll(/^LangString (\w+) /gm)].map((match) => match[1]).sort();
  assert.equal(messageKeys(files[0]).length, 27);
  assert.deepEqual(messageKeys(files[0]), messageKeys(files[1]));
  for (const text of files) assert.doesNotMatch(text, /\{\{product_name\}\}|\{product_name\}/);
});

test("the production UI is wired to the native Codex usage provider", async () => {
  const [app, provider] = await Promise.all([
    readFile(new URL("src/App.tsx", root), "utf8"),
    readFile(new URL("src-tauri/src/codex_usage.rs", root), "utf8"),
  ]);
  assert.doesNotMatch(app, /mockUsage|mocks\/usage/);
  assert.match(app, /invoke<UsageState>\("refresh_usage"\)/);
  assert.match(provider, /account\/rateLimits\/read/);
});

test("metric cards select the persisted hero metric without a selector bar", async () => {
  const [app, usage] = await Promise.all([
    readFile(new URL("src/App.tsx", root), "utf8"),
    readFile(new URL("src/usage.ts", root), "utf8"),
  ]);
  assert.match(app, /selectedHeroMetric\(data, heroSelection, nowSeconds, language\)/);
  assert.match(app, /onSelect=\{\(\) => selectHero\("fiveHours"\)\}/);
  assert.match(app, /onSelect=\{\(\) => selectHero\("weekly"\)\}/);
  assert.match(app, /onSelect=\{\(\) => selectHero\("credits"\)\}/);
  assert.match(app, /onSelect=\{\(\) => selectHero\("reset"\)\}/);
  assert.doesNotMatch(app, /hero-selector/);
  assert.match(usage, /meroa\.hero-selection\.v1/);
  assert.match(usage, /: "weekly"/);
});

test("refresh and freshness use the last valid snapshot without mock data", async () => {
  const [app, usage, backend] = await Promise.all([
    readFile(new URL("src/App.tsx", root), "utf8"),
    readFile(new URL("src/usage.ts", root), "utf8"),
    readFile(new URL("src-tauri/src/lib.rs", root), "utf8"),
  ]);
  assert.match(app, /relativeUpdatedLabel\(data\.fetchedAt, language, nowSeconds\)/);
  assert.match(usage, /STALE_AFTER_SECONDS = 10 \* 60/);
  assert.match(backend, /AUTO_REFRESH_INTERVAL: Duration = Duration::from_secs\(5 \* 60\)/);
  assert.match(backend, /refresh_in_progress/);
  assert.match(backend, /reset_auto_refresh\(&store\)/);
});

test("the tray renders one selected percentage and retains both quotas in its localized tooltip", async () => {
  const backend = await readFile(new URL("src-tauri/src/lib.rs", root), "utf8");
  assert.match(backend, /render_tray_icon\(value, size\)/);
  assert.match(backend, /experience::text\(lang, "tray.usage"\)/);
  const [en, it] = await Promise.all([readJson("src/locales/en.json"), readJson("src/locales/it.json")]);
  assert.equal(en.tray.usage, "MEROA\n5 hours: {fiveHours}%\nWeekly: {weekly}%");
  assert.equal(it.tray.usage, "MEROA\n5 ore: {fiveHours}%\nSettimanale: {weekly}%");
  assert.match(backend, /TrayMode::Auto/);
  assert.match(backend, /TrayMode::FiveHours/);
  assert.match(backend, /TrayMode::Weekly/);
  assert.doesNotMatch(backend, /weekly_width|separator_width/);
});

test("visual controls share the local icon system and secondary icon token", async () => {
  const [icon, metricIcon, styles] = await Promise.all([
    readFile(new URL("src/components/Icon.tsx", root), "utf8"),
    readFile(new URL("src/components/MetricIcon.tsx", root), "utf8"),
    readFile(new URL("src/styles/global.css", root), "utf8"),
  ]);
  assert.match(icon, /fill="currentColor"/);
  assert.doesNotMatch(icon, /#000|black/);
  assert.match(metricIcon, /className="metric-icon"/);
  assert.match(styles, /--icon-secondary: var\(--text-secondary\)/);
  assert.match(styles, /\.icon-button \{[\s\S]*?color: var\(--icon-secondary\)/);
});

test("every metric value uses the shared Space Grotesk typography with a readable percent unit", async () => {
  const [metricRow, styles, gauge] = await Promise.all([
    readFile(new URL("src/components/MetricRow.tsx", root), "utf8"),
    readFile(new URL("src/styles/global.css", root), "utf8"),
    readFile(new URL("src/components/DottedGauge.tsx", root), "utf8"),
  ]);
  assert.match(metricRow, /function MetricValue/);
  assert.match(metricRow, /metric-row__value-unit/);
  assert.match(styles, /\.metric-row__value \{[\s\S]*?font-family: "Space Grotesk"/);
  assert.match(styles, /font-variant-numeric: tabular-nums/);
  assert.match(styles, /\.metric-row__value-unit \{[\s\S]*?font-size: \.85em/);
  assert.match(gauge, /gauge__value-number/);
});

test("the Hero uses Space Grotesk for every dynamic value and its percent symbol", async () => {
  const [gauge, styles] = await Promise.all([
    readFile(new URL("src/components/DottedGauge.tsx", root), "utf8"),
    readFile(new URL("src/styles/global.css", root), "utf8"),
  ]);
  assert.match(gauge, /gauge__value-number/);
  assert.match(gauge, /gauge__value-unit/);
  assert.match(styles, /\.gauge__value \{[\s\S]*?font-family: "Space Grotesk"/);
  assert.match(styles, /\.gauge__value-unit \{[\s\S]*?font-family: "Space Grotesk"/);
  assert.match(styles, /\.gauge__value-unit \{[\s\S]*?font-size: \.87em/);
  assert.doesNotMatch(styles.match(/\.gauge__value \{[\s\S]*?\n\}/)?.[0] ?? "", /Doto/);
});

test("Reset uses the larger single-line duration variant while the other Hero modes remain unchanged", async () => {
  const [app, gauge, styles] = await Promise.all([
    readFile(new URL("src/App.tsx", root), "utf8"),
    readFile(new URL("src/components/DottedGauge.tsx", root), "utf8"),
    readFile(new URL("src/styles/global.css", root), "utf8"),
  ]);
  assert.match(app, /heroMetric\.label === "reset" \? "duration" : "default"/);
  assert.match(gauge, /valueKind\?: "default" \| "duration"/);
  assert.match(styles, /\.gauge__value--duration \{[\s\S]*?max-width: 192px/);
  assert.match(styles, /\.gauge__value--duration \{[\s\S]*?font-size: 48px/);
  assert.match(styles, /white-space: nowrap/);
});

test("secondary navigation stays inside the popover and settings/about are frontend-only", async () => {
  const [app, menu, en, it] = await Promise.all([
    readFile(new URL("src/App.tsx", root), "utf8"),
    readFile(new URL("src/components/QuickMenu.tsx", root), "utf8"),
    readFile(new URL("src/locales/en.json", root), "utf8"),
    readFile(new URL("src/locales/it.json", root), "utf8"),
  ]);
  assert.match(app, /useState<"home" \| "settings" \| "about">/);
  assert.match(app, /onClick=\{\(\) => setView\(view === "about" && fromSettings \? "settings" : "home"\)\}/);
  assert.match(app, /page\.settings\.general/);
  assert.match(app, /page\.about\.localFirst/);
  assert.match(menu, /handleQuickMenuAction/);
  assert.match(menu, /disabled=\{item\.disabled\}/);
  assert.match(en, /"comingSoon": "Coming soon"/);
  assert.match(it, /"comingSoon": "In arrivo"/);
});

test("autostart uses the official plugin as the system source of truth", async () => {
  const [bridge, app, cargo, capability] = await Promise.all([
    readFile(new URL("src/autostart.ts", root), "utf8"),
    readFile(new URL("src/App.tsx", root), "utf8"),
    readFile(new URL("src-tauri/Cargo.toml", root), "utf8"),
    readFile(new URL("src-tauri/capabilities/default.json", root), "utf8"),
  ]);
  assert.match(bridge, /@tauri-apps\/plugin-autostart/);
  assert.match(bridge, /isEnabled\(\)/);
  assert.match(bridge, /await enable\(\)/);
  assert.match(bridge, /await disable\(\)/);
  assert.match(bridge, /AUTOSTART_CHOICE_KEY/);
  assert.match(bridge, /indexedDB\.open\(AUTOSTART_DATABASE, 1\)/);
  const load = bridge.slice(bridge.indexOf("export async function loadAutostartState"), bridge.indexOf("export async function setAutostartEnabled"));
  assert.doesNotMatch(load, /enable\(|writeChoice/);
  assert.match(bridge, /await writeChoice\(shouldEnable \? "user-enabled" : "user-disabled"\)/);
  assert.match(bridge, /return readAutostartState\(\)/);
  assert.match(bridge, /\(state === "enabled"\) !== shouldEnable/);
  assert.match(app, /loadAutostartState\(\)/);
  assert.match(app, /readAutostartState\(\)/);
  assert.match(app, /setAutostartEnabled\(currentState !== "enabled"\)/);
  assert.match(cargo, /tauri-plugin-autostart = "2"/);
  assert.match(capability, /autostart:default/);
});

test("single-instance uses the existing show and positioning path without tray patches", async () => {
  const [backend, cargo] = await Promise.all([
    readFile(new URL("src-tauri/src/lib.rs", root), "utf8"),
    readFile(new URL("src-tauri/Cargo.toml", root), "utf8"),
  ]);
  assert.match(cargo, /tauri-plugin-single-instance = "2"/);
  assert.match(backend, /tauri_plugin_single_instance::init\(\|app, _argv, _cwd\| \{\s*show_popover\(app\);/);
  assert.ok(backend.indexOf("tauri_plugin_single_instance::init") < backend.indexOf("tauri_plugin_autostart::init"));
  assert.match(backend, /fn show_popover\(app: &AppHandle\)/);
  assert.match(backend, /let _ = position_popover\(app, None\);/);
  assert.match(backend, /fn toggle_popover[\s\S]*?show_popover\(app\);/);
  assert.doesNotMatch(backend, /NIF_GUID|NOTIFYICON_VERSION_4|Shell_NotifyIconW|vendor\/tray-icon/);
});

test("menu action icons share the MEROA stroke language and keep exit unambiguous", async () => {
  const icon = await readFile(new URL("src/components/Icon.tsx", root), "utf8");
  assert.match(icon, /const menuStroke = \{/);
  assert.match(icon, /settings: <><path \{\.\.\.menuStroke\} d="M19\.43 12\.98/);
  assert.match(icon, /settings:[\s\S]*?<circle \{\.\.\.menuStroke\} cx="13" cy="12" r="2\.5"/);
  assert.match(icon, /info: <><circle \{\.\.\.menuStroke\} cx="12" cy="12" r="8\.7"/);
  assert.match(icon, /info:[\s\S]*?d="M12 11\.1v5\.35"/);
  assert.match(icon, /power: <><path \{\.\.\.menuStroke\} d="M10 4\.5H5\.5v15H10"/);
  assert.match(icon, /power:[\s\S]*?d="M13 12h7\.5m-3\.5-4 4 4-4 4"/);
  assert.doesNotMatch(icon, /settings:[\s\S]*?dottedStroke/);
  assert.doesNotMatch(icon, /info:[\s\S]*?dottedStroke/);
  assert.doesNotMatch(icon, /power:[\s\S]*?dottedStroke/);
});

test("internal exit schedules the native tray quit path on the Tauri main thread", async () => {
  const [app, menu, backend, lifecycle] = await Promise.all([
    readFile(new URL("src/App.tsx", root), "utf8"),
    readFile(new URL("src/components/QuickMenu.tsx", root), "utf8"),
    readFile(new URL("src-tauri/src/lib.rs", root), "utf8"),
    readFile(new URL("src-tauri/src/codex_usage.rs", root), "utf8"),
  ]);
  assert.match(app, /await requestNativeQuit\(invoke\)/);
  assert.match(menu, /handleQuickMenuAction/);
  assert.match(backend, /fn quit_application\(app: &AppHandle\) \{\s*codex_usage::terminate_active_child\(\);\s*app\.exit\(0\);/);
  assert.match(backend, /"quit" => \{\s*quit_application\(app\);/);
  assert.match(backend, /fn quit_application_command\(app: AppHandle\) -> Result<\(\), String> \{\s*let app_for_exit = app\.clone\(\);\s*app\.run_on_main_thread\(move \|\| quit_application\(&app_for_exit\)\)/);
  assert.match(lifecycle, /const CHILD_REAP_TIMEOUT: Duration = Duration::from_secs\(2\)/);
  assert.match(lifecycle, /active\.take\(\)[\s\S]*?drop\(active\);\s*terminate_child\(child\);/);
});
