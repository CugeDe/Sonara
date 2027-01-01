// Run with Node.js 20+ and Playwright installed outside the project.
const { chromium, webkit } = require('playwright');
const { spawn, execFileSync } = require('node:child_process');
const assert = require('node:assert/strict');
const { once } = require('node:events');

const fs = require('node:fs');
const os = require('node:os');
const path = require('node:path');
const live = process.argv.includes('--live-read-only');

async function checkLive(page) {
  const snapshot = await page.evaluate(() => ({
    demo: data.demo, count: data.outputs.length, source: source(),
    output: data.outputs.find(o => o.id === source()?.output),
    playing: document.querySelector('#wave').classList.contains('playing'),
    volume: document.querySelector('#percent').textContent
  }));
  assert.equal(snapshot.demo, false);
  const list = kind => JSON.parse(execFileSync('pactl', ['-f', 'json', 'list', kind]));
  const sinks = list('sinks').filter(s => s.name !== 'auto_null');
  assert.equal(snapshot.count, sinks.length);
  const streams = list('sink-inputs').filter(i => i.properties['node.name']?.startsWith('bluez_input.'));
  if (!streams.length) {
    assert(!snapshot.playing);
    console.log(sinks.length, 'outputs, no Bluetooth stream to verify');
    return;
  }
  const {source, output} = snapshot;
  assert(source && output, 'Bluetooth stream missing in Remote');
  const prefix = 'bluez_input.' + source.id.replaceAll(':', '_') + '.';
  const input = streams.find(i => i.properties['node.name'].startsWith(prefix));
  const sink = sinks.find(s => s.index === input?.sink);
  assert(sink && sink.name === output.id, 'Incorrect destination');
  assert.equal(source.muted, input.mute);
  const values = Object.values(input.volume || {}).map(ch => ch.value);
  if (values.length) assert.equal(snapshot.volume, Math.round(Math.max(...values)*100/65536) + ' %');
  assert.equal(snapshot.playing, source.state === 'active' && !input.corked &&
    !input.mute && !sink.mute && sink.state === 'RUNNING');
  console.log(sinks.length, 'outputs, Bluetooth path verified, playing:', snapshot.playing);
}

async function check(engine, port) {
  // Isolate saved profiles so no automatic route can touch the user's audio.
  const config = fs.mkdtempSync(path.join(os.tmpdir(), 'sonara-test-'));
  const child = spawn('target/release/sonara', ['serve', ...(live ? [] : ['--demo']), '--port', String(port)], {env:{...process.env, XDG_CONFIG_HOME:config}});
  child.stdout.on('end', () => { if (!child.killed) child.stdout.emit('error', Error('Server exited')); });
  let browser;
  try {
    const [chunk] = await once(child.stdout, 'data', { signal: AbortSignal.timeout(6000) });
    const url = new URL(chunk.toString().match(/http:\S+/)[0]);
    const api = path => url.origin + '/api/' + path;
    assert.equal((await fetch(api('state'))).status, 401);
    assert.equal((await fetch(api('state'), {headers:{Origin:'https://example.org'}})).status, 403);
    browser = await engine.launch({executablePath:process.env[engine.name()+"_PATH"]});
    const page = await browser.newPage({ viewport: {width:375,height:812}, isMobile:true, hasTouch:true });
    page.setDefaultTimeout(5000);
    const errors = [];
    page.on('pageerror', e => errors.push(e.message));
    page.on('console', m => { if (/Content Security Policy/i.test(m.text())) errors.push('CSP'); });
    let commands = 0;
    if (live) await page.route('**/api/control', route => {
      commands++;
      return route.abort();
    });
    await page.goto(url.href);
    await page.waitForSelector('#panel');
    assert.equal(page.url(),url.origin+'/');
    const replay = await fetch(api('pair'), {method:'POST', headers:{'Content-Type':'application/json'},
      body:JSON.stringify({code:url.hash.slice(6)})});
    assert.equal(replay.status,401);
    await page.waitForFunction(() => socket?.readyState === 1);
    if (!live) await page.evaluate(() => {
      // Hold a stable fixture while testing labels that exceed the viewport.
      busy = true;
      window.original = data;
      const fixture = structuredClone(data);
      fixture.outputs[0].running = false;
      fixture.outputs[0].name = 'USB_' + 'LongAudioDevice'.repeat(6);
      fixture.sources[0].name = 'Bluetooth_' + 'LongSourceName'.repeat(6);
      render(fixture);
    });
    if (!live) assert.equal(await page.textContent('#status'), 'En pause');
    for (const width of [320, 375, 430, 812]) {
      await page.setViewportSize({width, height:width === 812 ? 375 : 812});
      const overflow = await page.evaluate(() => {
        const right = document.documentElement.clientWidth;
        if (document.documentElement.scrollWidth > innerWidth) return ['horizontal scroll'];
        return [...document.querySelectorAll('body *:not(option)')]
          .filter(e => e.getBoundingClientRect().right > right + 1)
          .map(e => e.id || e.tagName);
      });
      assert.deepEqual(overflow, [], engine.name() + ' overflow at ' + width + ': ' + overflow.join(','));
    }
    await page.setViewportSize({width:375, height:812});
    if (live) {
      await checkLive(page);
      assert.equal(commands, 0);
      assert.deepEqual(errors, []);
      console.log(engine.name(), 'read-only OK');
      return;
    }
    await page.evaluate(() => { render(window.original); busy = false; });
    if (engine === chromium && process.env.SONARA_SCREENSHOT) {
      await page.screenshot({path:process.env.SONARA_SCREENSHOT, animations:'disabled'});
    }
    await page.route('**/api/state', route => route.abort());
    await page.evaluate(() => { window.firstSocket = socket; socket.close(); });
    await page.waitForSelector('#panel', {state:'hidden'});
    await page.waitForEvent('requestfailed', req => req.url() === api('state'));
    assert.equal(await page.isVisible('#panel'), false);
    await page.unroute('**/api/state');
    await page.evaluate(() => window.dispatchEvent(new Event('online')));
    await page.waitForFunction(() => socket && socket !== window.firstSocket && socket.readyState === 1);
    const refresh = page.waitForResponse(r => r.url() === api('state') && r.ok());
    await page.evaluate(() => document.dispatchEvent(new Event('visibilitychange')));
    await refresh;
    await page.waitForFunction(() => socket?.readyState === 1);
    await page.locator('summary').first().click();
    await page.selectOption('#profileMode','reconnect');
    await page.click('#save');
    await page.waitForFunction(() => data.profiles.phone?.mode === 'reconnect');
    await page.selectOption('#output','hdmi');
    await page.click('#recall');
    await page.waitForFunction(() => data.following?.output === 'usb');
    await page.click('#forget');
    await page.waitForFunction(() => !data.profiles.phone);
    await page.locator('summary').last().click();
    await page.click('#discover');
    await page.waitForFunction(() => el('servers').textContent.includes('Aucun serveur'));
    assert.equal(fs.existsSync(path.join(config, 'sonara', 'profiles.json')), false);
    await page.selectOption('#output','hdmi');
    await page.click('#route');
    await page.waitForFunction(() => document.querySelector('#path').textContent.includes('HDMI'));
    await page.locator('#volume').press('Home');
    await page.waitForFunction(() => data.sources[0].volume === 0);
    await page.click('#mute');
    await page.waitForFunction(() => data.sources[0].muted);
    await page.click('#route');
    await page.waitForFunction(() => !data.following);
    await page.click('#connect');
    await page.waitForFunction(() => !data.sources[0].state);
    assert.equal(await page.locator('#wave.playing').count(), 0);
    await page.selectOption('#source','tablet');
    await page.click('#connect');
    await page.waitForFunction(() => data.sources[1].state === 'idle');
    await page.reload();
    await page.waitForSelector('#panel');
    const session = await page.evaluate(() => sessionStorage.getItem('sonara'));
    await page.click('#logout');
    await page.waitForSelector('#login');
    const revoked = await fetch(api('state'), {headers:{Authorization:'Bearer ' + session}});
    assert.equal(revoked.status, 401);
    assert.deepEqual(errors,[]);
    console.log(engine.name(), 'OK');
  } finally {
    child.kill();
    await browser?.close();
    fs.rmSync(config, {recursive:true, force:true});
  }
}
(async () => {await check(chromium,18787); await check(webkit,18788);})().catch(e=>{
  console.error(String(e).replace(/pair=[a-f0-9]+/g,'pair=…')); process.exitCode=1;
});
