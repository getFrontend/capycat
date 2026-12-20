// node capture.js <outdir> <from> <to> [times...]  -> JPEG frames
const { chromium } = require('playwright');
const fs = require('fs');
(async () => {
  const [out, from, to, ...times] = process.argv.slice(2);
  fs.mkdirSync(out, { recursive: true });
  const browser = await chromium.launch({ args: ['--disable-gpu-vsync'] });
  const page = await browser.newPage({ viewport: { width: 1920, height: 1080 } });
  page.on('console', m => { if (m.type() === 'error') console.error('PAGE', m.text()); });
  page.on('pageerror', e => console.error('PAGEERR', e.message));
  await page.goto('http://127.0.0.1:8765/index.html?capture=1');
  await page.evaluate(() => window.ready);
  const list = times.length ? times.map(Number) : null;
  const n0 = list ? 0 : +from, n1 = list ? list.length : +to;
  const t0 = Date.now();
  for (let i = n0; i < n1; i++) {
    const t = list ? list[i] : i / 60;
    const data = await page.evaluate(async t => { await window.renderAt(t); return window.frameJpeg(0.94); }, t);
    const name = list ? `still_${String(t).replace('.', '_')}.jpg` : `${String(i).padStart(5, '0')}.jpg`;
    fs.writeFileSync(`${out}/${name}`, Buffer.from(data.split(',')[1], 'base64'));
  }
  console.log(`done ${n1 - n0} frames in ${((Date.now() - t0) / 1000).toFixed(1)}s`);
  await browser.close();
})();
