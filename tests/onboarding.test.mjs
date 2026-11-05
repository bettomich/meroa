import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import { createRequire } from "node:module";
import test from "node:test";
import ts from "typescript";

async function load(path, stubs = {}) {
  const url = new URL(path, import.meta.url);
  const source = await readFile(url, "utf8");
  const { outputText } = ts.transpileModule(source, { compilerOptions: {
    target: ts.ScriptTarget.ES2022, module: ts.ModuleKind.CommonJS, esModuleInterop: true,
  } });
  const require = createRequire(url);
  const module = { exports: {} };
  new Function("require", "module", "exports", outputText)((name) => stubs[name] ?? require(name), module, module.exports);
  return module.exports;
}

function storage() {
  const data = new Map();
  return { getItem: (key) => data.get(key) ?? null, setItem: (key, value) => data.set(key, String(value)) };
}

test("language choice overrides the system locale and survives a reload", async () => {
  const language = await load("../src/i18n/language.ts");
  globalThis.window = { localStorage: storage() };
  assert.equal(language.savedLanguage(), null);
  assert.equal(language.languageFromLocale("it-IT"), "it");
  assert.equal(language.languageFromLocale("en-US"), "en");
  assert.equal(language.languageFromLocale("de-DE"), "en");
  for (const value of ["it", "en", "it"]) {
    assert.equal(language.persistLanguage(value), true);
    const reloaded = await load("../src/i18n/language.ts");
    assert.equal(reloaded.savedLanguage(), value);
  }
  window.localStorage.setItem(language.LANGUAGE_STORAGE_KEY, "invalid");
  assert.equal(language.savedLanguage(), null);
  globalThis.window = { get localStorage() { throw new Error("blocked"); } };
  assert.equal(language.savedLanguage(), null);
  assert.equal(language.persistLanguage("en"), false);
  delete globalThis.window;
});

test("first launch, deferred setup, upgrade and storage failure have deterministic onboarding", async () => {
  const setup = await load("../src/connection.ts", {
    "@tauri-apps/api/core": {}, "@tauri-apps/api/event": {},
  });
  globalThis.window = { localStorage: storage() };
  assert.equal(setup.needsOnboarding(), true);
  assert.equal(setup.finishOnboarding(), true);
  assert.equal(setup.needsOnboarding(), false);
  globalThis.window = { localStorage: storage() };
  window.localStorage.setItem("meroa.autostart-choice.v1", "user-disabled");
  assert.equal(setup.needsOnboarding(), false);
  globalThis.window = { get localStorage() { throw new Error("blocked"); } };
  assert.equal(setup.needsOnboarding(), true);
  assert.equal(setup.finishOnboarding(), false);
  delete globalThis.window;
});

test("autostart only changes after an explicit preference and confirms Windows state", async () => {
  let enabled = false;
  const calls = [];
  const plugin = {
    isEnabled: async () => enabled,
    enable: async () => { enabled = true; calls.push("enable"); },
    disable: async () => { enabled = false; calls.push("disable"); },
  };
  globalThis.localStorage = storage();
  const autostart = await load("../src/autostart.ts", { "@tauri-apps/plugin-autostart": plugin });
  assert.equal(await autostart.loadAutostartState(), "disabled");
  assert.deepEqual(calls, []);
  assert.equal(await autostart.setAutostartEnabled(true), "enabled");
  assert.equal(await autostart.loadAutostartState(), "enabled");
  assert.equal(await autostart.setAutostartEnabled(false), "disabled");
  assert.deepEqual(calls, ["enable", "disable"]);
  plugin.enable = async () => {}; // Windows silently refusing a change must be reported.
  const refusing = await load("../src/autostart.ts", { "@tauri-apps/plugin-autostart": plugin });
  await assert.rejects(refusing.setAutostartEnabled(true));
  delete globalThis.localStorage;
});
