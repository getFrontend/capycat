// CapyCat promo: every frame is a pure function of time t (seconds).
'use strict';

const W = 1920, H = 1080, FPS = 60, DURATION = 62;
const cv = document.getElementById('c');
const ctx = cv.getContext('2d');

const DISPLAY = '"Inter Display", "Inter", sans-serif';
const TEXT = '"Inter", sans-serif';

// ---------------------------------------------------------------- helpers
const clamp = (v, a = 0, b = 1) => Math.max(a, Math.min(b, v));
const lerp = (a, b, k) => a + (b - a) * k;
const prog = (t, a, b) => clamp((t - a) / (b - a));
const easeOut = k => 1 - Math.pow(1 - k, 3);
const easeOutQuint = k => 1 - Math.pow(1 - k, 5);
const easeIn = k => k * k * k;
const easeInOut = k => (k < 0.5 ? 4 * k * k * k : 1 - Math.pow(-2 * k + 2, 3) / 2);
const spring = k => (k <= 0 ? 0 : k >= 1.6 ? 1 : 1 - Math.exp(-6.5 * k) * Math.cos(11 * k));

// Apple-like entrance: fade, rise and unblur; optional exit.
function reveal(t, tin, dur = 0.8, tout = Infinity, outDur = 0.45) {
  const a = easeOut(prog(t, tin, tin + dur));
  const o = Number.isFinite(tout) ? easeIn(prog(t, tout, tout + outDur)) : 0;
  return {
    alpha: a * (1 - o),
    dy: (1 - a) * 36 - o * 24,
    blur: (1 - a) * 14 + o * 10,
    k: a,
  };
}

function font(size, weight = 600, family = DISPLAY) {
  return `${weight} ${size}px ${family}`;
}

function text(str, x, y, o = {}) {
  const r = o.reveal || { alpha: 1, dy: 0, blur: 0 };
  if (r.alpha <= 0.002) return;
  ctx.save();
  ctx.globalAlpha *= r.alpha * (o.alpha ?? 1);
  if (r.blur > 0.3) ctx.filter = `blur(${r.blur.toFixed(1)}px)`;
  ctx.font = font(o.size || 64, o.weight || 600, o.family || DISPLAY);
  ctx.letterSpacing = (o.tracking ?? -0.02 * (o.size || 64)).toFixed(2) + 'px';
  ctx.textAlign = o.align || 'center';
  ctx.textBaseline = o.baseline || 'alphabetic';
  let fill = o.color || '#f5f5f7';
  if (o.gradient) {
    const w = ctx.measureText(str).width;
    const x0 = o.align === 'left' ? 0 : o.align === 'right' ? -w : -w / 2;
    const g = ctx.createLinearGradient(x0, -(o.size || 64) * 0.8, x0 + w, 0);
    o.gradient.forEach((c, i) => g.addColorStop(i / (o.gradient.length - 1), c));
    fill = g;
  }
  ctx.fillStyle = fill;
  const sc = o.scale ?? 1;
  ctx.translate(x, y + r.dy);
  if (sc !== 1) ctx.scale(sc, sc);
  ctx.fillText(str, 0, 0);
  if (o.shine != null && o.shine > 0 && o.shine < 1) {
    // A light sweep across the letters.
    const w = ctx.measureText(str).width;
    const x0 = o.align === 'left' ? 0 : -w / 2;
    const sx = x0 - 200 + (w + 400) * o.shine;
    const g = ctx.createLinearGradient(sx - 120, 0, sx + 120, 0);
    g.addColorStop(0, 'rgba(255,255,255,0)');
    g.addColorStop(0.5, 'rgba(255,255,255,0.75)');
    g.addColorStop(1, 'rgba(255,255,255,0)');
    ctx.globalCompositeOperation = 'source-atop';
    ctx.fillStyle = g;
    ctx.fillText(str, 0, 0);
  }
  ctx.restore();
}

function rrect(x, y, w, h, r) {
  ctx.beginPath();
  ctx.roundRect(x, y, w, h, r);
}

function glow(x, y, r, color, alpha = 1) {
  if (alpha <= 0) return;
  ctx.save();
  ctx.globalAlpha *= alpha;
  const g = ctx.createRadialGradient(x, y, 0, x, y, r);
  g.addColorStop(0, color);
  g.addColorStop(1, 'rgba(0,0,0,0)');
  ctx.fillStyle = g;
  ctx.fillRect(x - r, y - r, r * 2, r * 2);
  ctx.restore();
}

function fill(color) {
  ctx.fillStyle = color;
  ctx.fillRect(0, 0, W, H);
}

// ------------------------------------------------------------ pet clips
const CLIPS = ['kapi_hello', 'kapi_type', 'mood_focus', 'mood_caps', 'mood_worry',
  'mood_happy', 'murko_privacy', 'hero_capy', 'hero_cat', 'hero_dog', 'hero_panda',
  'hero_duck', 'hero_pig'];
const meta = {};
const images = new Map();
let pending = [];
let icon = null;

function frameOf(name, ct) {
  const m = meta[name];
  return clamp(Math.floor(ct * FPS + 1e-6), 0, m.frames.length - 1);
}

function getImg(name, idx) {
  const key = name + '/' + idx;
  const im = images.get(key);
  if (im && im.complete && im.naturalWidth) return im;
  if (!im) {
    const img = new Image();
    img.src = `clips/${name}/${String(idx).padStart(4, '0')}.png`;
    images.set(key, img);
    pending.push(img.decode().catch(() => {}));
  } else {
    pending.push(im.decode().catch(() => {}));
  }
  return null;
}

function bubbleLayout(str) {
  ctx.font = `600 12.5px ${TEXT}`;
  ctx.letterSpacing = '0px';
  const maxW = 214;
  const words = str.split(' ');
  const lines = [];
  let line = '';
  for (const w of words) {
    const tryLine = line ? line + ' ' + w : w;
    if (ctx.measureText(tryLine).width > maxW && line) {
      lines.push(line);
      line = w;
    } else line = tryLine;
  }
  if (line) lines.push(line);
  const tw = Math.max(...lines.map(l => ctx.measureText(l).width));
  return { lines, tw, th: lines.length * 15.5 };
}

const TIP = { kapi: [116, 84], other: [140, 84] };

// Draws a clip frame. (x, y) is the top-left of the pet canvas on screen,
// ds = screen pixels per logical pet pixel.
function drawPet(name, ct, x, y, ds, o = {}) {
  const m = meta[name];
  const idx = frameOf(name, ct);
  const img = getImg(name, idx);
  const f = m.frames[idx];
  ctx.save();
  ctx.globalAlpha *= o.alpha ?? 1;
  ctx.translate(x, y);
  ctx.scale(ds, ds);
  if (o.shadow !== false) {
    // Soft contact shadow under the keyboard.
    ctx.save();
    ctx.translate(140, 312);
    ctx.scale(1, 0.13);
    const g = ctx.createRadialGradient(0, 0, 0, 0, 0, 150);
    g.addColorStop(0, `rgba(0,0,0,${o.shadowAlpha ?? 0.28})`);
    g.addColorStop(1, 'rgba(0,0,0,0)');
    ctx.fillStyle = g;
    ctx.fillRect(-150, -150, 300, 300);
    ctx.restore();
  }
  if (img) ctx.drawImage(img, 0, 0, img.naturalWidth / m.scale, img.naturalHeight / m.scale);
  if (o.speed !== false && f.s > 0) {
    ctx.font = `700 7.6px ${TEXT}`;
    ctx.letterSpacing = '0.2px';
    ctx.fillStyle = '#8EF098';
    ctx.textBaseline = 'middle';
    ctx.textAlign = 'left';
    ctx.fillText(`${f.s} зн/хв`, 40, 308.5);
  }
  if (o.bubble && f.b) {
    // How long until this bubble goes away (for a quick shrink).
    let left = 0;
    for (let j = idx; j < m.frames.length && m.frames[j].b === f.b && left < 20; j++) left++;
    const tail = idx + left >= m.frames.length ? 1 : clamp(left / 9);
    const pop = spring(f.a / 0.42) * tail;
    if (pop > 0.01) {
      const { lines, tw, th } = bubbleLayout(f.b);
      const bw = clamp(tw + 22, 70, 236), bh = th + 14;
      const bx = Math.max((280 - bw) / 2, 2), by = Math.max(68 - bh, 2);
      const tip = name.includes('capy') || name.includes('kapi') ? TIP.kapi : TIP.other;
      const tx = clamp(tip[0], bx + 18, bx + bw - 18);
      ctx.save();
      ctx.translate(tip[0], tip[1]);
      ctx.scale(pop, pop);
      ctx.translate(-tip[0], -tip[1]);
      ctx.globalAlpha *= clamp(pop * 1.5);
      ctx.shadowColor = 'rgba(40,25,10,0.18)';
      ctx.shadowBlur = 8;
      ctx.shadowOffsetY = 3;
      ctx.beginPath();
      ctx.roundRect(bx, by, bw, bh, 12);
      ctx.moveTo(tx - 8, by + bh - 2);
      ctx.lineTo(tip[0], tip[1]);
      ctx.lineTo(tx + 8, by + bh - 2);
      ctx.closePath();
      ctx.fillStyle = '#FFFDF6';
      ctx.fill();
      ctx.shadowColor = 'transparent';
      ctx.lineWidth = 1.6;
      ctx.strokeStyle = '#5B4636';
      ctx.beginPath();
      ctx.roundRect(bx, by, bw, bh, 12);
      ctx.stroke();
      ctx.beginPath();
      ctx.moveTo(tx - 8, by + bh - 0.8);
      ctx.lineTo(tip[0], tip[1]);
      ctx.lineTo(tx + 8, by + bh - 0.8);
      ctx.stroke();
      ctx.fillStyle = '#FFFDF6';
      ctx.fillRect(tx - 7, by + bh - 3, 14, 3.5);
      ctx.fillStyle = '#3C2C20';
      ctx.textAlign = 'center';
      ctx.textBaseline = 'top';
      lines.forEach((l, i) => ctx.fillText(l, bx + bw / 2, by + 7.5 + i * 15.5));
      ctx.restore();
    }
  }
  ctx.restore();
  return f;
}

// --------------------------------------------------------------- scenes
const UA_BLUE = '#0A64D6', UA_YELLOW = '#FFD200';
const TANGERINE = ['#FFB547', '#FF7A2F', '#FF4D6D', '#C04BFF'];

function sceneIntro(t) {
  fill('#000');
  // A warm light slowly wakes up behind the words.
  const g = easeInOut(prog(t, 2.6, 6.0));
  glow(960, 600, lerp(200, 1100, g), 'rgba(255,140,60,0.55)', g * 0.9);
  glow(960, 620, lerp(80, 520, g), 'rgba(255,200,120,0.6)', g * 0.7);
  text('Кожне натискання.', 960, 575, {
    size: 104, weight: 700, reveal: reveal(t, 0.45, 1.0, 2.65, 0.5),
  });
  const r2 = reveal(t, 3.05, 1.0, 5.35, 0.55);
  text('Тепер — разом.', 960, 575, {
    size: 116, weight: 700, reveal: r2, gradient: TANGERINE,
    scale: lerp(1.06, 1, easeOut(prog(t, 3.05, 5.5))),
  });
}

function sceneReveal(t) {
  const lt = t - 6;
  fill('#060403');
  glow(960, 760, 1050, 'rgba(120,64,24,0.55)', 1);
  glow(lerp(960, 560, easeInOut(prog(lt, 2.5, 3.6))), 640, 520, 'rgba(255,170,90,0.28)', 1);
  const rise = easeOutQuint(prog(lt, 0.0, 1.5));
  const move = easeInOut(prog(lt, 2.5, 3.6));
  const ds = 2.0;
  const cx = lerp(960, 560, move);
  const x = cx - 140 * ds;
  const y = 1080 - 317 * ds - 70 + (1 - rise) * 160;
  ctx.save();
  ctx.globalAlpha = rise;
  drawPet('kapi_hello', lt, x, y, ds, { bubble: true, shadowAlpha: 0.5 });
  ctx.restore();
  const tx = 930;
  text('CapyCat', tx, 520, {
    size: 196, weight: 800, align: 'left', gradient: TANGERINE, tracking: -6,
    reveal: reveal(lt, 2.95, 1.0), shine: prog(lt, 4.3, 5.3),
  });
  text('Друкарський улюбленець', tx + 6, 620, {
    size: 50, weight: 600, align: 'left', color: '#f5f5f7', reveal: reveal(lt, 3.45, 0.9),
  });
  text('для твого робочого столу.', tx + 6, 682, {
    size: 50, weight: 600, align: 'left', color: '#86868b', reveal: reveal(lt, 3.6, 0.9),
  });
  // Ukrainian flag pill.
  const r = reveal(lt, 4.1, 0.9);
  if (r.alpha > 0) {
    ctx.save();
    ctx.globalAlpha = r.alpha;
    ctx.translate(tx + 6, 760 + r.dy);
    rrect(0, 0, 410, 58, 29);
    ctx.fillStyle = 'rgba(255,255,255,0.09)';
    ctx.fill();
    ctx.strokeStyle = 'rgba(255,255,255,0.16)';
    ctx.lineWidth = 1.5;
    ctx.stroke();
    rrect(22, 17, 36, 12, [6, 6, 0, 0]);
    ctx.fillStyle = UA_BLUE;
    ctx.fill();
    rrect(22, 29, 36, 12, [0, 0, 6, 6]);
    ctx.fillStyle = UA_YELLOW;
    ctx.fill();
    ctx.restore();
    text('Повністю українською', tx + 6 + 76, 799, {
      size: 26, weight: 600, align: 'left', family: TEXT, color: '#f5f5f7', tracking: 0,
      reveal: { alpha: r.alpha, dy: r.dy, blur: 0 },
    });
  }
}

const TYPE_LINE = 'Привіт, світ! Сьогодні пишемо разом.';

function sceneTyping(t) {
  const lt = t - 12;
  fill('#f5f5f7');
  glow(1460, 640, 700, 'rgba(255,190,120,0.25)', 1);
  const cam = lerp(1, 1.035, easeInOut(prog(lt, 0, 8)));
  ctx.save();
  ctx.translate(960, 560);
  ctx.scale(cam, cam);
  ctx.translate(-960, -560);
  text('Відчуває кожну клавішу.', 960, 158, {
    size: 80, weight: 700, color: '#1d1d1f', reveal: reveal(lt, 0.1, 0.9),
  });
  text('Лапка б’є саме ту клавішу, яку ти натискаєш, і рахує швидкість.', 960, 222, {
    size: 32, weight: 500, family: TEXT, tracking: -0.3, color: '#6e6e73', reveal: reveal(lt, 0.35, 0.9),
  });
  // Editor window.
  const m = meta.kapi_type.frames[frameOf('kapi_type', lt)];
  const e = easeOutQuint(prog(lt, 0.15, 1.2));
  const ex = 150 - (1 - e) * 220, ey = 330, ew = 880, eh = 500;
  ctx.save();
  ctx.globalAlpha = e;
  ctx.shadowColor = 'rgba(0,0,0,0.13)';
  ctx.shadowBlur = 70;
  ctx.shadowOffsetY = 26;
  rrect(ex, ey, ew, eh, 30);
  ctx.fillStyle = '#fff';
  ctx.fill();
  ctx.shadowColor = 'transparent';
  ctx.fillStyle = '#f2f2f4';
  rrect(ex, ey, ew, 64, [30, 30, 0, 0]);
  ctx.fill();
  ['#ff5f57', '#febc2e', '#28c840'].forEach((c, i) => {
    ctx.beginPath();
    ctx.arc(ex + 34 + i * 26, ey + 32, 8, 0, Math.PI * 2);
    ctx.fillStyle = c;
    ctx.fill();
  });
  ctx.font = `600 22px ${TEXT}`;
  ctx.letterSpacing = '0px';
  ctx.fillStyle = '#6e6e73';
  ctx.textAlign = 'center';
  ctx.textBaseline = 'middle';
  ctx.fillText('Нотатка.txt', ex + ew / 2, ey + 33);
  // Saved badge after Ctrl+S.
  const saveT = 6.37;
  const sv = spring(prog(lt, saveT, saveT + 0.5) * 1.6 / 1.0);
  if (lt > saveT) {
    ctx.save();
    ctx.translate(ex + ew - 120, ey + 32);
    ctx.scale(sv, sv);
    rrect(-90, -20, 180, 40, 20);
    ctx.fillStyle = '#e3f9e8';
    ctx.fill();
    ctx.strokeStyle = '#1f9d48';
    ctx.lineWidth = 3;
    ctx.lineCap = 'round';
    ctx.lineJoin = 'round';
    ctx.beginPath();
    ctx.moveTo(-64, 0);
    ctx.lineTo(-57, 7);
    ctx.lineTo(-44, -7);
    ctx.stroke();
    ctx.font = `700 19px ${TEXT}`;
    ctx.fillStyle = '#1f9d48';
    ctx.textAlign = 'left';
    ctx.fillText('Збережено', -34, 1);
    ctx.restore();
  }
  // Typed text with a caret.
  const typed = TYPE_LINE.slice(0, Math.min(m.k, TYPE_LINE.length));
  ctx.font = `500 46px ${DISPLAY}`;
  ctx.letterSpacing = '-0.6px';
  ctx.fillStyle = '#1d1d1f';
  ctx.textAlign = 'left';
  ctx.textBaseline = 'alphabetic';
  const words = typed.split(' ');
  const lines = [''];
  for (const w of words) {
    const tryLine = lines[lines.length - 1] ? lines[lines.length - 1] + ' ' + w : w;
    if (ctx.measureText(tryLine).width > ew - 120) lines.push(w);
    else lines[lines.length - 1] = tryLine;
  }
  if (m.k > TYPE_LINE.length) lines.push('');
  lines.forEach((l, i) => ctx.fillText(l, ex + 60, ey + 150 + i * 62));
  const last = lines[lines.length - 1];
  const cx = ex + 60 + ctx.measureText(last).width + 4;
  const cy = ey + 150 + (lines.length - 1) * 62;
  const typingNow = m.k > 0 && m.k <= TYPE_LINE.length;
  if (typingNow || Math.floor(lt * 2) % 2 === 0) {
    ctx.fillStyle = '#FF7A2F';
    ctx.fillRect(cx, cy - 40, 4, 50);
  }
  // Speed readout.
  ctx.fillStyle = '#ececf0';
  ctx.fillRect(ex + 60, ey + eh - 150, ew - 120, 2);
  const shown = m.s;
  ctx.restore();
  text(shown > 0 ? `${shown}` : '—', ex + 60, ey + eh - 48, {
    size: 84, weight: 800, align: 'left', gradient: ['#FF9F43', '#FF4D6D'],
    reveal: { alpha: e, dy: 0, blur: 0 }, tracking: -2,
  });
  ctx.font = font(84, 800);
  ctx.letterSpacing = '-2px';
  const nw = ctx.measureText(shown > 0 ? `${shown}` : '—').width;
  text('зн/хв', ex + 60 + nw + 16, ey + eh - 50, {
    size: 34, weight: 600, align: 'left', color: '#86868b', reveal: { alpha: e, dy: 0, blur: 0 },
  });
  text('швидкість друку', ex + ew - 60, ey + eh - 52, {
    size: 26, weight: 500, family: TEXT, tracking: 0, align: 'right', color: '#a1a1a6',
    reveal: { alpha: e, dy: 0, blur: 0 },
  });
  // Kapi.
  const p = easeOutQuint(prog(lt, 0.25, 1.3));
  const ds = 2.1;
  ctx.save();
  ctx.globalAlpha = p;
  drawPet('kapi_type', lt, 1130 + (1 - p) * 200, 300, ds, { bubble: true });
  ctx.restore();
  ctx.restore();
}

const MOODS = [
  { clip: 'mood_focus', name: 'Зосередження', hint: 'на швидкому друці', bg: ['#eef1ff', '#d6defe'], ink: '#3d4fd1' },
  { clip: 'mood_caps', name: 'Здивування', hint: 'від Caps Lock', bg: ['#fff8de', '#ffe9a6'], ink: '#b27600' },
  { clip: 'mood_worry', name: 'Підтримка', hint: 'після серії Backspace', bg: ['#e6f8f0', '#c9eedd'], ink: '#18865a' },
  { clip: 'mood_happy', name: 'Радість', hint: 'коли погладиш', bg: ['#ffeef4', '#ffd2e1'], ink: '#d23a72' },
];

function sceneMoods(t) {
  const lt = t - 20;
  fill('#fbfbfd');
  text('Справжні емоції.', 960, 160, { size: 88, weight: 700, color: '#1d1d1f', reveal: reveal(lt, 0.1, 0.9) });
  text('Зосереджується, дивується, хвилюється й радіє разом із тобою.', 960, 226, {
    size: 32, weight: 500, family: TEXT, tracking: -0.3, color: '#6e6e73', reveal: reveal(lt, 0.35, 0.9),
  });
  const cw = 405, ch = 640, gap = 32;
  const x0 = (W - (cw * 4 + gap * 3)) / 2;
  MOODS.forEach((mo, i) => {
    const k = spring(prog(lt, 0.35 + i * 0.14, 1.95 + i * 0.14) * 1.6);
    const a = clamp(prog(lt, 0.35 + i * 0.14, 0.85 + i * 0.14));
    const x = x0 + i * (cw + gap), y = 300 + (1 - k) * 160;
    ctx.save();
    ctx.globalAlpha = a;
    ctx.shadowColor = 'rgba(0,0,0,0.08)';
    ctx.shadowBlur = 40;
    ctx.shadowOffsetY = 18;
    const g = ctx.createLinearGradient(x, y, x, y + ch);
    g.addColorStop(0, mo.bg[0]);
    g.addColorStop(1, mo.bg[1]);
    rrect(x, y, cw, ch, 40);
    ctx.fillStyle = g;
    ctx.fill();
    ctx.shadowColor = 'transparent';
    // Inner highlight for a glassy, voluminous card.
    const hl = ctx.createLinearGradient(x, y, x, y + 200);
    hl.addColorStop(0, 'rgba(255,255,255,0.75)');
    hl.addColorStop(1, 'rgba(255,255,255,0)');
    rrect(x + 2, y + 2, cw - 4, 200, [38, 38, 0, 0]);
    ctx.fillStyle = hl;
    ctx.fill();
    ctx.save();
    rrect(x, y, cw, ch, 40);
    ctx.clip();
    drawPet(mo.clip, lt, x + cw / 2 - 140 * 1.32, y + 28, 1.32, { bubble: true, shadowAlpha: 0.18 });
    ctx.restore();
    ctx.restore();
    text(mo.name, x + 36, y + ch - 82, {
      size: 42, weight: 700, align: 'left', color: '#1d1d1f', reveal: { alpha: a, dy: 0, blur: 0 },
    });
    text(mo.hint, x + 36, y + ch - 38, {
      size: 25, weight: 500, family: TEXT, tracking: 0, align: 'left', color: mo.ink,
      reveal: { alpha: a, dy: 0, blur: 0 },
    });
  });
}

function sceneLogin(t) {
  const lt = t - 28;
  fill('#000');
  glow(1440, 560, 760, 'rgba(70,90,255,0.30)', 1);
  glow(1440, 700, 420, 'rgba(255,140,60,0.22)', 1);
  text('Пароль?', 150, 300, { size: 120, weight: 800, align: 'left', reveal: reveal(lt, 0.1, 0.9), tracking: -4 });
  text('Очі закриті.', 150, 430, {
    size: 120, weight: 800, align: 'left', reveal: reveal(lt, 0.45, 0.9), tracking: -4,
    gradient: ['#7aa7ff', '#a77bff', '#ff7ac6'],
  });
  text('У полі пароля тваринка закриває очі лапками,', 152, 515, {
    size: 32, weight: 500, family: TEXT, tracking: -0.3, align: 'left', color: '#a1a1a6', reveal: reveal(lt, 0.8, 0.9),
  });
  text('а натискання не рахуються й не анімуються.', 152, 558, {
    size: 32, weight: 500, family: TEXT, tracking: -0.3, align: 'left', color: '#a1a1a6', reveal: reveal(lt, 0.9, 0.9),
  });
  const m = meta.murko_privacy.frames[frameOf('murko_privacy', lt)];
  const r = reveal(lt, 0.6, 1.0);
  const cx = 150, cy = 630 + r.dy, cw = 700, chh = 330;
  ctx.save();
  ctx.globalAlpha = r.alpha;
  rrect(cx, cy, cw, chh, 32);
  ctx.fillStyle = 'rgba(28,28,30,0.92)';
  ctx.fill();
  ctx.strokeStyle = 'rgba(255,255,255,0.10)';
  ctx.lineWidth = 1.5;
  ctx.stroke();
  const user = 'мурко'.slice(0, Math.min(m.k, 5));
  const dots = Math.max(0, m.k - 5);
  const fields = [
    { label: 'Ім’я', y: cy + 40, value: user, active: m.k < 5 || lt < 0.5 },
    { label: 'Пароль', y: cy + 175, value: '•'.repeat(dots), active: m.k >= 5 && lt >= 0.5 },
  ];
  for (const f of fields) {
    ctx.font = `600 22px ${TEXT}`;
    ctx.letterSpacing = '0px';
    ctx.fillStyle = '#86868b';
    ctx.textAlign = 'left';
    ctx.textBaseline = 'alphabetic';
    ctx.fillText(f.label, cx + 40, f.y + 18);
    rrect(cx + 40, f.y + 34, cw - 80, 76, 18);
    ctx.fillStyle = '#2c2c2e';
    ctx.fill();
    if (f.active) {
      ctx.lineWidth = 3;
      ctx.strokeStyle = '#4c8dff';
      ctx.stroke();
    }
    ctx.font = f.label === 'Пароль' ? `700 40px ${TEXT}` : `500 32px ${TEXT}`;
    ctx.letterSpacing = f.label === 'Пароль' ? '6px' : '0px';
    ctx.fillStyle = '#f5f5f7';
    ctx.fillText(f.value, cx + 66, f.y + 84);
    if (f.active && Math.floor(lt * 2.2) % 2 === 0) {
      const w = ctx.measureText(f.value).width;
      ctx.fillStyle = '#4c8dff';
      ctx.fillRect(cx + 68 + w, f.y + 52, 3, 40);
    }
  }
  // Small lock glyph.
  ctx.save();
  ctx.translate(cx + cw - 86, cy + 245);
  ctx.strokeStyle = m.c > 0.5 ? '#7aa7ff' : '#636366';
  ctx.lineWidth = 3.5;
  ctx.beginPath();
  ctx.arc(0, -6, 11, Math.PI, 0);
  ctx.stroke();
  rrect(-17, -6, 34, 26, 6);
  ctx.fillStyle = ctx.strokeStyle;
  ctx.fill();
  ctx.restore();
  ctx.restore();
  const p = easeOutQuint(prog(lt, 0.2, 1.3));
  ctx.save();
  ctx.globalAlpha = p;
  drawPet('murko_privacy', lt, 1440 - 140 * 2.05, 1080 - 317 * 2.05 - 50 + (1 - p) * 120, 2.05, {
    bubble: true, shadowAlpha: 0.6,
  });
  ctx.restore();
}

const HEROES = [
  { clip: 'hero_capy', name: 'Капі', tag: 'капібара з мандаринкою' },
  { clip: 'hero_cat', name: 'Мурко', tag: 'рудий котик' },
  { clip: 'hero_dog', name: 'Сірко', tag: 'песик у жовтій хустинці' },
  { clip: 'hero_panda', name: 'Лея', tag: 'панда з гілочкою бамбука' },
  { clip: 'hero_duck', name: 'Соня', tag: 'каченя з волошкою' },
  { clip: 'hero_pig', name: 'Міла', tag: 'свинка у віночку' },
];

function sceneHeroes(t) {
  const lt = t - 34;
  fill('#f5f5f7');
  glow(960, 700, 800, 'rgba(255,200,150,0.30)', 1);
  text('Шість героїв.', 960, 150, { size: 88, weight: 700, color: '#1d1d1f', reveal: reveal(lt, 0.1, 0.9) });
  text('Обирай свого. У кожного свій характер і свої жарти.', 960, 214, {
    size: 32, weight: 500, family: TEXT, tracking: -0.3, color: '#6e6e73', reveal: reveal(lt, 0.35, 0.9),
  });
  let f = 0;
  for (let i = 1; i <= 5; i++) f += easeInOut(prog(lt, 0.95 + (i - 1) * 0.92, 0.95 + (i - 1) * 0.92 + 0.5));
  const morph = easeInOut(prog(lt, 5.75, 6.85));
  const enter = easeOutQuint(prog(lt, 0.15, 1.1));
  const order = HEROES.map((h, i) => i).sort((a, b) => Math.abs(b - f) - Math.abs(a - f));
  for (const i of order) {
    const h = HEROES[i];
    const d = i - f;
    const ad = Math.min(Math.abs(d), 1.6);
    // Carousel.
    const cxA = 960 + d * 560;
    const dsA = lerp(1.95, 1.05, Math.min(ad, 1)) - Math.max(0, ad - 1) * 0.2;
    const aA = clamp(1 - Math.max(0, Math.abs(d) - 1.2) * 1.2) * (Math.abs(d) < 0.5 ? 1 : 0.55 + 0.45 * (1 - Math.min(ad, 1)));
    const bottomA = 870;
    // Row of six.
    const cxB = 960 + (i - 2.5) * 292;
    const dsB = 0.98;
    const bottomB = 890;
    const cx = lerp(cxA, cxB, morph);
    const ds = lerp(dsA, dsB, morph);
    const bottom = lerp(bottomA, bottomB, morph);
    const alpha = lerp(aA, 1, morph) * enter;
    drawPet(h.clip, lt, cx - 140 * ds, bottom - 317 * ds + (1 - enter) * 120, ds, {
      alpha, speed: false, shadowAlpha: 0.22,
    });
  }
  // Name of the focused hero.
  const fi = Math.round(f);
  const near = 1 - Math.min(1, Math.abs(f - fi) * 2.2);
  const nameA = near * (1 - easeOut(prog(lt, 5.6, 6.0))) * enter;
  text(HEROES[fi].name, 960, 950, { size: 62, weight: 700, color: '#1d1d1f', alpha: nameA, tracking: -1 });
  text(HEROES[fi].tag, 960, 998, {
    size: 28, weight: 500, family: TEXT, tracking: 0, color: '#86868b', alpha: nameA,
  });
  HEROES.forEach((h, i) => {
    const a = easeOut(prog(lt, 6.55 + i * 0.06, 7.25 + i * 0.06));
    text(h.name, 960 + (i - 2.5) * 292, 950, {
      size: 38, weight: 700, color: '#1d1d1f', reveal: { alpha: a, dy: (1 - a) * 20, blur: 0 }, tracking: -0.5,
    });
  });
}

function sceneRust(t) {
  const lt = t - 42;
  fill('#000');
  const g1 = easeOut(prog(lt, 0, 1.6));
  glow(960, 560, 900, 'rgba(255,110,40,0.30)', g1);
  const out = easeIn(prog(lt, 2.35, 2.85));
  const z = lerp(1.08, 1, easeOut(prog(lt, 0.2, 2.6)));
  text('Написано на', 960, 400, {
    size: 70, weight: 600, color: '#f5f5f7', reveal: reveal(lt, 0.15, 0.9), alpha: 1 - out,
  });
  text('Rust.', 960, 640, {
    size: 260, weight: 800, tracking: -10, gradient: ['#FFC46B', '#FF7A2F', '#E8452C'],
    reveal: reveal(lt, 0.45, 1.0), alpha: 1 - out, scale: z, shine: prog(lt, 1.2, 2.2),
  });
  text('Без браузера всередині. Без GPU. Лише швидкий нативний код.', 960, 760, {
    size: 32, weight: 500, family: TEXT, tracking: -0.3, color: '#a1a1a6', reveal: reveal(lt, 0.9, 0.9), alpha: 1 - out,
  });
  const cols = [
    { big: '< 1 МБ', a: 'Уся програма.', b: 'Без інсталятора й залежностей.' },
    { big: '60 к/с', a: 'Плавна анімація.', b: 'Векторна графіка, жодних спрайтів.' },
    { big: '0', a: 'Рядків мережевого коду.', b: 'Текст ніколи не зберігається.' },
  ];
  cols.forEach((c, i) => {
    const x = 960 + (i - 1) * 560;
    const tin = 2.9 + i * 0.28;
    let big = c.big;
    if (i === 1) {
      const n = Math.round(60 * easeOut(prog(lt, tin, tin + 1.0)));
      big = `${n} к/с`;
    }
    text(big, x, 560, {
      size: 150, weight: 800, tracking: -5, gradient: ['#FFC46B', '#FF7A2F', '#FF4D6D'], reveal: reveal(lt, tin, 0.9),
    });
    text(c.a, x, 650, { size: 36, weight: 700, color: '#f5f5f7', reveal: reveal(lt, tin + 0.15, 0.9) });
    text(c.b, x, 698, {
      size: 27, weight: 500, family: TEXT, tracking: 0, color: '#86868b', reveal: reveal(lt, tin + 0.25, 0.9),
    });
  });
}

function wallpaper(x, y, w, h, stops, glowAt) {
  const g = ctx.createLinearGradient(x, y, x + w, y + h);
  stops.forEach((c, i) => g.addColorStop(i / (stops.length - 1), c));
  ctx.fillStyle = g;
  ctx.fillRect(x, y, w, h);
  if (glowAt) {
    const r = ctx.createRadialGradient(x + w * glowAt[0], y + h * glowAt[1], 0, x + w * glowAt[0], y + h * glowAt[1], w * 0.7);
    r.addColorStop(0, glowAt[2]);
    r.addColorStop(1, 'rgba(0,0,0,0)');
    ctx.fillStyle = r;
    ctx.fillRect(x, y, w, h);
  }
}

function sceneDesktop(t) {
  const lt = t - 48;
  fill('#f5f5f7');
  text('Живе на твоєму робочому столі.', 960, 150, {
    size: 80, weight: 700, color: '#1d1d1f', reveal: reveal(lt, 0.1, 0.9),
  });
  text('Windows 10/11 і macOS. Поверх усіх вікон, а кліки проходять наскрізь.', 960, 214, {
    size: 32, weight: 500, family: TEXT, tracking: -0.3, color: '#6e6e73', reveal: reveal(lt, 0.35, 0.9),
  });
  const cam = lerp(1.0, 1.04, easeInOut(prog(lt, 0, 6)));
  ctx.save();
  ctx.translate(960, 640);
  ctx.scale(cam, cam);
  ctx.translate(-960, -640);
  // Monitor.
  const m1 = easeOutQuint(prog(lt, 0.25, 1.4));
  ctx.save();
  ctx.globalAlpha = m1;
  ctx.translate(0, (1 - m1) * 140);
  const sx = 150, sy = 300, sw = 900, sh = 520;
  ctx.fillStyle = '#c7c7cc';
  ctx.beginPath();
  ctx.moveTo(sx + sw / 2 - 50, sy + sh + 20);
  ctx.lineTo(sx + sw / 2 + 50, sy + sh + 20);
  ctx.lineTo(sx + sw / 2 + 70, sy + sh + 110);
  ctx.lineTo(sx + sw / 2 - 70, sy + sh + 110);
  ctx.fill();
  rrect(sx + sw / 2 - 170, sy + sh + 104, 340, 16, 8);
  ctx.fillStyle = '#b8b8bd';
  ctx.fill();
  ctx.shadowColor = 'rgba(0,0,0,0.22)';
  ctx.shadowBlur = 60;
  ctx.shadowOffsetY = 30;
  rrect(sx - 16, sy - 16, sw + 32, sh + 40, 26);
  ctx.fillStyle = '#1d1d1f';
  ctx.fill();
  ctx.shadowColor = 'transparent';
  ctx.save();
  rrect(sx, sy, sw, sh, 10);
  ctx.clip();
  wallpaper(sx, sy, sw, sh, ['#0b2a6b', '#1f5fd6', '#59a8ff'], [0.35, 0.75, 'rgba(160,220,255,0.65)']);
  // Some app windows.
  rrect(sx + 70, sy + 60, 420, 280, 10);
  ctx.fillStyle = 'rgba(255,255,255,0.92)';
  ctx.fill();
  for (let i = 0; i < 6; i++) {
    rrect(sx + 100, sy + 120 + i * 32, 200 + ((i * 97) % 160), 12, 6);
    ctx.fillStyle = '#d1d1d6';
    ctx.fill();
  }
  ctx.fillStyle = 'rgba(20,24,40,0.55)';
  ctx.fillRect(sx, sy + sh - 44, sw, 44);
  for (let i = 0; i < 7; i++) {
    rrect(sx + sw / 2 - 140 + i * 40, sy + sh - 34, 26, 26, 6);
    ctx.fillStyle = i === 0 ? '#7fb6ff' : 'rgba(255,255,255,0.35)';
    ctx.fill();
  }
  drawPet('hero_cat', lt, sx + sw - 250, sy + sh - 44 - 317 * 0.78 + 12, 0.78, { speed: false, shadow: false });
  ctx.restore();
  ctx.restore();
  text('Windows 10/11', 150 + 450, 975, {
    size: 34, weight: 700, color: '#1d1d1f', reveal: reveal(lt, 0.8, 0.8),
  });
  // Laptop.
  const m2 = easeOutQuint(prog(lt, 0.45, 1.6));
  ctx.save();
  ctx.globalAlpha = m2;
  ctx.translate(0, (1 - m2) * 140);
  const lx = 1150, ly = 400, lw = 640, lh = 400;
  ctx.shadowColor = 'rgba(0,0,0,0.22)';
  ctx.shadowBlur = 60;
  ctx.shadowOffsetY = 30;
  rrect(lx - 14, ly - 14, lw + 28, lh + 28, 22);
  ctx.fillStyle = '#1d1d1f';
  ctx.fill();
  ctx.shadowColor = 'transparent';
  ctx.beginPath();
  ctx.moveTo(lx - 70, ly + lh + 14);
  ctx.lineTo(lx + lw + 70, ly + lh + 14);
  ctx.lineTo(lx + lw + 50, ly + lh + 40);
  ctx.lineTo(lx - 50, ly + lh + 40);
  ctx.closePath();
  const bg = ctx.createLinearGradient(0, ly + lh + 14, 0, ly + lh + 40);
  bg.addColorStop(0, '#e5e5ea');
  bg.addColorStop(1, '#aeaeb2');
  ctx.fillStyle = bg;
  ctx.fill();
  rrect(lx + lw / 2 - 60, ly + lh + 14, 120, 8, [0, 0, 6, 6]);
  ctx.fillStyle = '#c7c7cc';
  ctx.fill();
  ctx.save();
  rrect(lx, ly, lw, lh, 8);
  ctx.clip();
  wallpaper(lx, ly, lw, lh, ['#3b1d6e', '#c2477c', '#ff9a5a'], [0.7, 0.3, 'rgba(255,210,150,0.55)']);
  ctx.fillStyle = 'rgba(255,255,255,0.55)';
  ctx.fillRect(lx, ly, lw, 18);
  rrect(lx + lw / 2 - 170, ly + lh - 46, 340, 38, 12);
  ctx.fillStyle = 'rgba(255,255,255,0.35)';
  ctx.fill();
  for (let i = 0; i < 8; i++) {
    rrect(lx + lw / 2 - 158 + i * 40, ly + lh - 40, 28, 28, 7);
    ctx.fillStyle = ['#ff8a3d', '#4c8dff', '#34c759', '#ffcc00', '#af52de', '#ff375f', '#5ac8fa', '#8e8e93'][i];
    ctx.fill();
  }
  drawPet('hero_capy', lt + 1.3, lx + lw - 200, ly + lh - 317 * 0.62 - 50, 0.62, { speed: false, shadow: false });
  ctx.restore();
  ctx.restore();
  text('macOS', lx + lw / 2, 975, { size: 34, weight: 700, color: '#1d1d1f', reveal: reveal(lt, 1.0, 0.8) });
  // Stats card.
  const s = spring(prog(lt, 2.2, 3.4) * 1.6);
  const sa = clamp(prog(lt, 2.2, 2.6));
  if (sa > 0) {
    const kx = 215, ky = 345 + (1 - s) * 80;
    ctx.save();
    ctx.globalAlpha = sa;
    ctx.translate(kx + 230, ky + 150);
    ctx.scale(lerp(0.9, 1, s), lerp(0.9, 1, s));
    ctx.translate(-(kx + 230), -(ky + 150));
    ctx.shadowColor = 'rgba(0,0,0,0.25)';
    ctx.shadowBlur = 80;
    ctx.shadowOffsetY = 30;
    rrect(kx, ky, 460, 300, 30);
    ctx.fillStyle = 'rgba(255,255,255,0.96)';
    ctx.fill();
    ctx.shadowColor = 'transparent';
    ctx.font = `700 28px ${DISPLAY}`;
    ctx.letterSpacing = '-0.4px';
    ctx.fillStyle = '#1d1d1f';
    ctx.textAlign = 'left';
    ctx.textBaseline = 'alphabetic';
    ctx.fillText('Статистика', kx + 34, ky + 58);
    const cnt = easeOut(prog(lt, 2.4, 4.4));
    const today = Math.round(12480 * cnt);
    const rows = [
      ['Сьогодні', `${today.toLocaleString('uk-UA')} клавіш`],
      ['Рекорд', `${Math.round(415 * cnt)} зн/хв`],
      ['Серія', `${Math.round(9 * cnt)} днів поспіль`],
    ];
    rows.forEach((r, i) => {
      const yy = ky + 120 + i * 60;
      ctx.font = `500 24px ${TEXT}`;
      ctx.letterSpacing = '0px';
      ctx.fillStyle = '#86868b';
      ctx.textAlign = 'left';
      ctx.fillText(r[0], kx + 34, yy);
      ctx.font = `700 26px ${TEXT}`;
      ctx.fillStyle = i === 1 ? '#FF6A2F' : '#1d1d1f';
      ctx.textAlign = 'right';
      ctx.fillText(r[1], kx + 426, yy);
      if (i < 2) {
        ctx.fillStyle = '#ececf0';
        ctx.fillRect(kx + 34, yy + 22, 392, 1.5);
      }
    });
    ctx.restore();
  }
  ctx.restore();
}

function sceneFinale(t) {
  const lt = t - 54;
  fill('#000');
  glow(960, 1150, 1100, 'rgba(255,120,50,0.38)', easeOut(prog(lt, 0, 2)));
  glow(960, 380, 700, 'rgba(120,80,255,0.16)', easeOut(prog(lt, 1, 3)));
  HEROES.forEach((h, i) => {
    const k = spring(prog(lt, 0.15 + i * 0.09, 1.75 + i * 0.09) * 1.6);
    const a = clamp(prog(lt, 0.15 + i * 0.09, 0.55 + i * 0.09));
    const ds = 0.86;
    const cx = 960 + (i - 2.5) * 270;
    drawPet(h.clip, lt + 2.0, cx - 140 * ds, 1040 - 317 * ds + (1 - k) * 200, ds, {
      alpha: a, speed: false, shadowAlpha: 0.6,
    });
  });
  // App icon.
  const ik = spring(prog(lt, 1.0, 2.2) * 1.6);
  const ia = clamp(prog(lt, 1.0, 1.35));
  if (icon && ia > 0) {
    ctx.save();
    ctx.globalAlpha = ia;
    ctx.translate(960, 205);
    ctx.scale(ik, ik);
    ctx.shadowColor = 'rgba(255,140,60,0.45)';
    ctx.shadowBlur = 60;
    ctx.drawImage(icon, -80, -80, 160, 160);
    ctx.restore();
  }
  text('CapyCat', 960, 440, {
    size: 190, weight: 800, tracking: -6, gradient: TANGERINE, reveal: reveal(lt, 1.5, 1.0),
    scale: lerp(1.06, 1, easeOut(prog(lt, 1.5, 4))), shine: prog(lt, 3.2, 4.3),
  });
  text('Повністю українською. Безкоштовно. Відкритий код.', 960, 520, {
    size: 38, weight: 600, color: '#d2d2d7', reveal: reveal(lt, 2.2, 0.9),
  });
  const r = reveal(lt, 2.8, 0.9);
  if (r.alpha > 0) {
    ctx.save();
    ctx.globalAlpha = r.alpha;
    rrect(960 - 300, 560 + r.dy, 600, 64, 32);
    ctx.fillStyle = 'rgba(255,255,255,0.10)';
    ctx.fill();
    ctx.strokeStyle = 'rgba(255,255,255,0.18)';
    ctx.lineWidth = 1.5;
    ctx.stroke();
    ctx.restore();
    text('github.com/getFrontend/capycat', 960, 602, {
      size: 28, weight: 600, family: TEXT, tracking: 0, color: '#f5f5f7', reveal: { alpha: r.alpha, dy: r.dy, blur: 0 },
    });
  }
}

const SCENES = [
  [0, 6, sceneIntro],
  [6, 12, sceneReveal],
  [12, 20, sceneTyping],
  [20, 28, sceneMoods],
  [28, 34, sceneLogin],
  [34, 42, sceneHeroes],
  [42, 48, sceneRust],
  [48, 54, sceneDesktop],
  [54, 62, sceneFinale],
];
const XF = 0.22; // crossfade half-length at cuts

function drawFrame(t) {
  ctx.setTransform(1, 0, 0, 1, 0, 0);
  ctx.globalAlpha = 1;
  ctx.filter = 'none';
  fill('#000');
  for (let i = 0; i < SCENES.length; i++) {
    const [a, b, fn] = SCENES[i];
    if (t < a - XF || t >= b + XF) continue;
    let alpha = 1;
    if (i > 0 && t < a + XF) alpha = easeInOut(prog(t, a - XF, a + XF));
    if (i > 0 && t < a - XF) continue;
    if (i === 0 && t >= b + XF) continue;
    ctx.save();
    ctx.globalAlpha = alpha;
    if (alpha < 1) {
      // Fade the incoming scene over the outgoing one with a slight zoom.
      const z = lerp(1.025, 1, alpha);
      ctx.translate(960, 540);
      ctx.scale(z, z);
      ctx.translate(-960, -540);
    }
    fn(t);
    ctx.restore();
  }
  // Fade out at the very end.
  const end = easeInOut(prog(t, DURATION - 1.2, DURATION - 0.05));
  if (end > 0) {
    ctx.fillStyle = `rgba(0,0,0,${end})`;
    ctx.fillRect(0, 0, W, H);
  }
  // A whisper of film grain-free vignette for depth.
  const v = ctx.createRadialGradient(960, 540, 600, 960, 540, 1250);
  v.addColorStop(0, 'rgba(0,0,0,0)');
  v.addColorStop(1, 'rgba(0,0,0,0.10)');
  ctx.fillStyle = v;
  ctx.fillRect(0, 0, W, H);
}

async function renderAt(t) {
  for (let pass = 0; pass < 4; pass++) {
    pending = [];
    drawFrame(t);
    if (!pending.length) break;
    await Promise.all(pending);
  }
  // Free frames that are well behind us.
  if (images.size > 900) {
    for (const [k, im] of images) {
      images.delete(k);
      if (images.size < 500) break;
    }
  }
}

window.ready = (async () => {
  await Promise.all(CLIPS.map(async n => {
    meta[n] = await (await fetch(`clips/${n}/meta.json`)).json();
  }));
  await Promise.all([
    document.fonts.load(`800 100px "Inter Display"`),
    document.fonts.load(`700 100px "Inter Display"`),
    document.fonts.load(`600 100px "Inter Display"`),
    document.fonts.load(`500 100px "Inter Display"`),
    document.fonts.load(`500 30px "Inter"`),
    document.fonts.load(`600 30px "Inter"`),
    document.fonts.load(`700 30px "Inter"`),
  ]);
  icon = new Image();
  icon.src = 'icon/icon_512x512@2x.png';
  await icon.decode();
  return true;
})();
window.renderAt = renderAt;
window.frameJpeg = (q = 0.94) => cv.toDataURL('image/jpeg', q);
window.DURATION = DURATION;

// Live preview when opened in a browser: ?t=12.5 shows one frame, else plays.
(async () => {
  await window.ready;
  const q = new URLSearchParams(location.search);
  if (q.has('capture')) return;
  if (q.has('t')) return renderAt(parseFloat(q.get('t')));
  const t0 = performance.now();
  const loop = async () => {
    const t = ((performance.now() - t0) / 1000) % DURATION;
    await renderAt(t);
    requestAnimationFrame(loop);
  };
  loop();
})();
