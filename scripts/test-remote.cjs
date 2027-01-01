// Run with Node.js 20+ and Playwright installed outside the project.
const { chromium, webkit } = require('playwright');
const { spawn } = require('node:child_process');
const assert = require('node:assert/strict');
const { once } = require('node:events');

async function check(engine, port) {
  const child = spawn('target/release/sonara', ['serve', '--demo', '--port', String(port)]);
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
    await page.goto(url.href);
    await page.waitForSelector('#panel');
    assert.equal(page.url(),url.origin+'/');
    const replay = await fetch(api('pair'), {method:'POST', headers:{'Content-Type':'application/json'},
      body:JSON.stringify({code:url.hash.slice(6)})});
    assert.equal(replay.status,401);
    await page.waitForFunction(() => socket?.readyState === 1);
    assert(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth));
    if (engine === chromium && process.env.SONARA_SCREENSHOT) {
      await page.screenshot({path:process.env.SONARA_SCREENSHOT, animations:'disabled'});
    }
    await page.evaluate(() => { window.firstSocket = socket; socket.close(); });
    await page.waitForFunction(() => socket && socket !== window.firstSocket && socket.readyState === 1);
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
    await page.selectOption('#source','tablet');
    await page.click('#connect');
    await page.waitForFunction(() => data.sources[1].state === 'idle');
    await page.reload();
    await page.waitForSelector('#panel');
    await page.click('#logout');
    await page.waitForSelector('#login');
    assert.deepEqual(errors,[]);
    console.log(engine.name(), 'OK');
  } finally {
    child.kill();
    await browser?.close();
  }
}
(async () => {await check(chromium,18787); await check(webkit,18788);})().catch(e=>{
  console.error(String(e).replace(/pair=[a-f0-9]+/g,'pair=…')); process.exitCode=1;
});
