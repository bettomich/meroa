const { chromium } = require('playwright-core');
const assert = require('node:assert/strict');
const before = process.argv.includes('before');
(async () => {
    const browser = await chromium.launch({ channel: 'msedge' });
    try {
        const page = await browser.newPage({ viewport: { width: 372, height: 760 }, colorScheme: 'dark', locale: 'it-IT' });
        page.setDefaultTimeout(6000);
        page.on('pageerror', e => assert.fail(e.message));
        await page.route('http://meroa.test/**', r => r.fulfill({ path: (before ? 'src-tauri/target/ui-before' : 'dist') + (new URL(r.request().url()).pathname === '/' ? '/index.html' : new URL(r.request().url()).pathname) }));
        await page.addInitScript(() => {
            localStorage.setItem('meroa.onboarding.v1', 'done');
            localStorage.setItem('meroa.language.v1', 'it');
            const now = Math.floor(Date.now() / 1000);
            window.sample = { status: 'available', data: { fiveHours: { kind: 'fiveHours', remainingPercent: 87 }, weekly: { kind: 'weekly', remainingPercent: 35 }, credits: { balance: '12.50' }, limitingWindow: { resetsAt: now + 312000 }, fetchedAt: now - 120 } };
            const callbacks = {}, events = {};
            window.send = (event, payload) => callbacks[events[event]]({ event, payload });
            window.isTauri = true;
            window.__TAURI_EVENT_PLUGIN_INTERNALS__ = { unregisterListener() { } };
            let n = 0;
            window.__TAURI_INTERNALS__ = { transformCallback(fn) { callbacks[++n] = fn; return n; }, unregisterCallback() { }, async invoke(cmd, args) {
                    if (cmd === 'plugin:event|listen') {
                        events[args.event] = args.handler;
                        return args.handler;
                    }
                    if (cmd === 'sync_popover_geometry')
                        return 186;
                    if (cmd === 'get_usage_state' || cmd === 'refresh_usage')
                        return window.sample;
                    if (cmd === 'get_connection_state')
                        return { status: 'connected', authenticated: true, verified: true };
                    if (cmd === 'get_update_state')
                        return { currentVersion: '0.5.0', automaticChecks: true, checkedAt: now };
                    return false;
                } };
        });
        const wait = () => page.waitForTimeout(600);
        const loc = s => page.locator(s);
        const snap = async (name) => { await wait(); console.log(name, await loc('main').boundingBox()); await loc('main').screenshot({ path: before ? 'src-tauri/target/' + name + '.png' : 'src-tauri/target/ui-check/' + name + '.png', omitBackground: true }); };
        await page.goto('http://meroa.test/');
        await wait();
        const c = await page.context().newCDPSession(page);
        await c.send('Performance.enable');
        const measure = async () => Object.fromEntries((await c.send('Performance.getMetrics')).metrics.map(m => [m.name, m.value]));
        const system = await browser.newBrowserCDPSession();
        const processes = async () => (await system.send("SystemInfo.getProcessInfo")).processInfo.filter(p => p.type === "renderer");
        const initial = await processes();
        let a = await measure();
        await page.waitForTimeout(5000);
        let b = await measure();
        console.log('5s task ms', 1000 * (b.TaskDuration - a.TaskDuration), 'heap', b.JSHeapUsedSize);
        const final = await processes();
        console.log("renderers CPU ms", final.reduce((sum, p) => sum + p.cpuTime, 0) * 1000 - initial.reduce((sum, p) => sum + p.cpuTime, 0) * 1000);
        console.log("renderer WS bytes", require("child_process").execFileSync("powershell.exe", ["-NoProfile", "-Command", "(Get-Process -Id " + final.map(p => p.id).join(",") + " | Measure-Object WorkingSet64 -Sum).Sum"]).toString().trim());
        if (!before) {
            await snap('compact');
            await loc('.expand').click();
        }
        await snap('expanded');
        await loc('[aria-label="Altre opzioni"]').click();
        await page.getByRole('menuitem', { name: 'Impostazioni' }).click();
        await snap('settings');
        if (!before) {
            const height = async () => Math.round((await loc('main').boundingBox()).height);
            assert.equal(await height(), 658);
            await page.emulateMedia({ colorScheme: 'light' });
            await snap('settings-light');
            assert.equal(await loc('html').getAttribute('data-theme'), 'light');
            await page.getByText('Chiaro', { exact: true }).click();
            await page.emulateMedia({ colorScheme: 'dark' });
            assert.equal(await loc('html').getAttribute('data-theme'), 'light');
            await page.getByText('Scuro', { exact: true }).click();
            await loc('#dot-color').selectOption('green');
            await loc('#tray-mode').selectOption('fiveHours');
            await loc('.settings-view').evaluate(e => e.scrollTop = e.scrollHeight);
            await snap('settings-end');
            assert.equal(await height(), 658);
            assert(await loc('.settings-view').evaluate(e => e.scrollTop > 0 && e.scrollWidth <= e.clientWidth));
            await loc('.info-link').click();
            await wait();
            await page.keyboard.press('Escape');
            await wait();
            await loc('[aria-labelledby="animations-label"]').click();
            await loc('.page-header__back').click();
            assert.equal(await page.evaluate(() => document.getAnimations().length), 0);
            await loc('.metric-row').last().click();
            assert(await loc('.gauge--duration').count());
            await loc('.expand').press('Enter');
            await wait();
            await page.waitForFunction(() => document.querySelector('main').offsetHeight === 450);
            await page.reload();
            await wait();
            assert.equal(await loc('html').getAttribute('data-theme'), 'dark');
            assert.equal(await loc('html').getAttribute('data-motion'), 'off');
            await loc('.providers button').press('ArrowRight');
            assert.equal(await loc('.providers button').getAttribute('title'), 'OpenAI · Codex');
            await page.evaluate(() => send('usage-updated', { ...sample, data: { ...sample.data, weekly: null, fiveHours: { remainingPercent: 0 } } }));
            await wait();
            assert.equal(await loc('.reading').count(), 1);
            assert.match(await loc('.reading').innerText(), /0%/);
            await page.evaluate(() => send('usage-updated', { status: 'stale', data: { ...sample.data, fiveHours: null }, message: 'connection.network' }));
            await wait();
            assert.equal(await loc('.reading').count(), 1);
            assert.match(await loc('.freshness').textContent(), /non aggiornati/);
            await page.evaluate(() => send('usage-updated', { status: 'error', message: 'connection.network' }));
            await wait();
            assert.equal(await loc('.reading').count(), 0);
            assert.match(await loc('.dial').innerText(), /Internet/);
            await page.evaluate(() => send('usage-sync', true));
            await loc('.sync-grid').waitFor();
            await page.evaluate(() => send('usage-sync', false));
            await page.evaluate(() => send('navigate-settings'));
            await wait();
            await page.emulateMedia({ reducedMotion: 'reduce' });
            await loc('[aria-labelledby="animations-label"]').click();
            assert.equal(await loc('html').getAttribute('data-motion'), 'off');
            await page.evaluate(() => send('work-height', 490));
            await wait();
            assert.equal(await height(), 490);
            await page.emulateMedia({ reducedMotion: 'no-preference' });
            await page.evaluate(() => send('widget-visible', false));
            await wait();
            assert.equal(await page.evaluate(() => document.getAnimations().length), 0);
            await page.evaluate(() => { send('widget-visible', true); send('work-height', 760); send('usage-updated', sample); });
            await wait();
            await loc('.expand').click();
            await wait();
            assert.equal(await height(), 588);
            assert.equal(await loc('.gauge').getAttribute('data-dot-color'), 'green');
            await loc('.metric-row').first().click();
            await snap('expanded-green');
            for (const balance of ['12', '29']) {
                await page.evaluate(v => send('usage-updated', { ...sample, data: { ...sample.data, credits: { balance: v } } }), balance);
                await wait();
                assert.equal(await loc('.credit-count').textContent(), balance);
                assert.equal(await loc('.credit-count').evaluate(el => getComputedStyle(el).getPropertyValue('--balance').trim()), balance);
            }
            await page.evaluate(() => send('navigate-settings'));
            await wait();
            assert.equal(await loc('#tray-mode').inputValue(), 'fiveHours');
            await page.getByRole('button', { name: 'Italiano' }).click();
            await wait();
            await page.keyboard.press('Escape');
            await wait();
            await loc('.expand').click();
            await wait();
            assert.equal(await loc('.expand').textContent(), 'Expand');
            console.log('PASS');
        }
    }
    finally {
        await browser.close();
    }
})();
