// A book (EPUB), drawn in pages. Every chapter is a file of the book in a frame of its own. It may run nothing: the files of a
// book come with "script-src 'none'" (Web.kt); the frame itself must allow it, or our own hands on the page would not work. Its text flows
// in columns as wide as the screen, and a page is one step to the side. The chapter before and the one after stand ready beside
// it, so that leafing goes on over the end of a chapter as inside it. The app says what to do by calling A.*, and reads what
// happens from the title of this page; what is longer it gets as the answer of a call. A place in a book is [chapter, letter]:
// it stays the same whatever the size of the letters.
const q = new URLSearchParams(location.search), root = 'own/', $ = document;
const say = { n: 0, ready: false, wrong: '', i: 0, c: 0, page: 0, pages: 1, all: 0, name: '', tap: 0, sel: null, out: '', turn: 0 };
let book = null, toc = [], cur = 0, frames = new Map(), sizes = [], texts = [], busy = false, marks = [], W = innerWidth, seen = null;
const look = { ground: q.get('ground') || '#ffffff', ink: q.get('ink') || '#1b1a1f', accent: '#' + (q.get('accent') || 'ff0084'), size: +(q.get('size') || 1), font: q.get('font') || 'own', gap: +(q.get('gap') || 1.5), plain: q.get('plain') === '1', top: +(q.get('top') || 60), bottom: +(q.get('bottom') || 56) };
const tell = () => { say.n++; $.title = JSON.stringify(say); };
const M = () => W > 700 ? 48 : 26, two = () => W > 820, high = () => innerHeight - look.top - look.bottom;

const join = (a, b) => { const u = new URL(b, 'https://x.invalid/' + a); return decodeURIComponent(u.pathname.slice(1)) + u.hash; };
const link = p => root + p.split('/').map(encodeURIComponent).join('/');
const xml = async p => new DOMParser().parseFromString(await (await fetch(link(p))).text(), 'application/xml');
const tag = (d, n) => [...d.getElementsByTagNameNS('*', n)];

async function open() {
    const c = await xml('META-INF/container.xml'), at = tag(c, 'rootfile')[0].getAttribute('full-path'), o = await xml(at);
    const items = new Map(tag(o, 'item').map(x => [x.getAttribute('id'), { p: join(at, x.getAttribute('href')), kind: x.getAttribute('media-type') || '', as: x.getAttribute('properties') || '' }]));
    const l = tag(o, 'itemref').filter(x => x.getAttribute('linear') !== 'no').map(x => items.get(x.getAttribute('idref'))).filter(x => x && /html|svg/.test(x.kind));
    book = l.map(x => x.p); if (!book.length) throw new Error('empty');
    const nav = [...items.values()].find(x => x.as.split(' ').includes('nav')), ncx = items.get(tag(o, 'spine')[0].getAttribute('toc')) || [...items.values()].find(x => /ncx/.test(x.kind));
    try { toc = nav ? leaves(await (await fetch(link(nav.p))).text(), nav.p) : ncx ? points(await xml(ncx.p), ncx.p) : []; } catch { toc = []; }
    toc = toc.filter(x => x.i >= 0 && x.name);
}
const at_ = (h, from) => { const [p, id] = join(from, h).split('#'); return { i: book.indexOf(p), id: id || '' }; };
function leaves(s, from) {
    const d = new DOMParser().parseFromString(s, 'text/html'), n = [...d.querySelectorAll('nav')].find(x => (x.getAttribute('epub:type') || '').includes('toc')) || d.querySelector('nav'), o = [];
    const go = (l, deep) => { for (const x of l.children) { const a = x.querySelector(':scope > a, :scope > span'); if (a) o.push({ name: a.textContent.trim().replace(/\s+/g, ' '), deep, ...(a.getAttribute('href') ? at_(a.getAttribute('href'), from) : { i: -1, id: '' }) }); const k = x.querySelector(':scope > ol'); if (k) go(k, deep + 1); } };
    const l = n && n.querySelector('ol'); if (l) go(l, 0); return o;
}
function points(d, from) {
    const o = [], go = (e, deep) => { for (const x of e.children) if (x.localName === 'navPoint') { const t = tag(x, 'text')[0], c = [...x.children].find(y => y.localName === 'content'); o.push({ name: (t ? t.textContent : '').trim().replace(/\s+/g, ' '), deep, ...at_(c.getAttribute('src'), from) }); go(x, deep + 1); } };
    go(tag(d, 'navMap')[0], 0); return o;
}

// ---- how it looks
const FONTS = { own: '', serif: '"Noto Serif",Georgia,serif', sans: 'Inter,"Noto Sans",system-ui,sans-serif', poppins: 'Poppins,Inter,sans-serif', mono: '"Droid Sans Mono",monospace' };
function sheet() {
    const m = M(), w = two() ? (W - 4 * m) / 2 : W - 2 * m, f = FONTS[look.font], h = high();
    return `html{height:${h}px!important;overflow:hidden!important;margin:0!important;padding:0!important;background:transparent!important;font-size:${(18 * look.size).toFixed(2)}px!important;-webkit-text-size-adjust:none;touch-action:none;writing-mode:horizontal-tb!important;direction:ltr!important;color:${look.ink}}
body{box-sizing:border-box!important;height:${h}px!important;width:auto!important;max-width:none!important;min-height:0!important;margin:0!important;padding:0 ${m}px!important;border:0!important;background:transparent!important;column-width:${w}px!important;column-gap:${2 * m}px!important;column-fill:auto!important;font-size:1rem!important;line-height:${look.gap}!important;overflow-wrap:break-word;-webkit-hyphens:auto;hyphens:auto;orphans:2;widows:2;-webkit-user-select:text;user-select:text;-webkit-touch-callout:none;position:static!important;direction:ltr!important;writing-mode:horizontal-tb!important}
p,li,dd,blockquote{line-height:${look.gap}!important}
img,svg,video{max-width:100%!important;max-height:${h - 8}px!important;object-fit:contain;break-inside:avoid;height:auto}
svg image{max-height:none!important}
pre,code{white-space:pre-wrap!important;overflow-wrap:anywhere}table{max-width:100%!important;font-size:.85em}
h1,h2,h3,h4,h5,h6{break-after:avoid;-webkit-hyphens:none;hyphens:none;line-height:1.25!important}
a,a *{color:${look.accent}!important;text-decoration:none!important}
::selection{background:${look.accent}55}::highlight(kept){background:#ffd54a66}::highlight(green){background:#5fd38a66}::highlight(blue){background:#6db3ff66}::highlight(pink){background:#ff7eb666}::highlight(found){background:${look.accent}66}
${look.plain ? '' : `body *{color:inherit;background-color:transparent!important;border-color:currentColor}body :not(a):not(a *){color:${look.ink}!important}`}
${f ? `body,body :not(pre):not(code):not(pre *){font-family:${f}!important}` : 'body{font-family:"Noto Serif",Georgia,serif}'}`;
}
/** Letters of a fixed size grow with the others. */
function loosen(d) { for (const s of d.styleSheets) { let r; try { r = s.cssRules; } catch { continue; } for (const x of r) if (x.style) { const m = /^([\d.]+)(px|pt)$/.exec(x.style.fontSize); if (m) x.style.fontSize = (m[1] * (m[2] === 'pt' ? 4 / 3 : 1) / 16) + 'rem'; if (/^[\d.]+(px|pt)$/.test(x.style.lineHeight)) x.style.lineHeight = ''; } } }

// ---- letters and where they stand
const walk = d => d.createTreeWalker(d.body, NodeFilter.SHOW_TEXT, x => /^(style|script)$/i.test(x.parentNode.localName) ? 2 : 1);
function node(d, c) { const w = walk(d); let x, last = null; while ((x = w.nextNode())) { if (c < x.length) return [x, c]; c -= x.length; last = x; } return last ? [last, last.length] : [d.body, 0]; }
function count(d, n, o) { const w = walk(d); let x, c = 0; if (n.nodeType !== 3) { const k = n.childNodes[o] || null; while ((x = w.nextNode())) { if (k ? k === x || k.contains(x) || (k.compareDocumentPosition(x) & 4) : !(n.contains(x) || (n.compareDocumentPosition(x) & 2))) return c; c += x.length; } return c; } while ((x = w.nextNode())) { if (x === n) return c + o; c += x.length; } return c; }
function range(d, a, b) { const r = d.createRange(), s = node(d, a), e = node(d, b); r.setStart(...s); r.setEnd(...e); return r; }
const scroller = f => f.doc.scrollingElement || f.doc.documentElement;
const pageOf = (f, x) => Math.max(0, Math.min(f.pages - 1, Math.floor((x + scroller(f).scrollLeft) / W)));
function pageAt(f, c) { const s = node(f.doc, c); if (s[0].nodeType !== 3) return 0; const r = f.doc.createRange(); r.setStart(s[0], Math.min(s[1], s[0].length)); r.setEnd(s[0], Math.min(s[1] + 1, s[0].length)); const b = r.getClientRects()[0] || s[0].parentNode.getBoundingClientRect(); return pageOf(f, b.left + 1); }
/** The first letter that is seen: where the reader is. */
function letter(f) { if (f.page === 0) return 0; const m = M(); for (let y = 6; y < high(); y += 24) for (const x of [m + 4, W / 3, W / 2]) { const r = f.doc.caretRangeFromPoint(x, y); if (r && r.startContainer.nodeType === 3) return count(f.doc, r.startContainer, r.startOffset); } return Math.round((sizes[f.i] || 0) * f.page / f.pages); }

// ---- the frames
function frame(i) {
    if (i < 0 || i >= book.length) return null; if (frames.has(i)) return frames.get(i);
    const e = $.createElement('iframe'); e.setAttribute('sandbox', 'allow-same-origin allow-scripts'); const f = { i, e, page: 0, pages: 1, doc: null, last: false }; frames.set(i, f);
    f.ready = new Promise(ok => { e.onload = () => { if (!e.contentDocument || e.contentDocument.URL === 'about:blank') return; f.doc = e.contentDocument; try { dress(f); hands(f); } catch (x) { console.warn(x); } ok(f); }; });
    e.src = link(book[i]); $.body.append(e); place(f, 0); return f;
}
function dress(f) {
    let s = f.doc.getElementById('astra-look'); if (!s) { loosen(f.doc); s = f.doc.createElementNS('http://www.w3.org/1999/xhtml', 'style'); s.id = 'astra-look'; (f.doc.head || f.doc.documentElement).append(s); } s.textContent = sheet();
    f.e.style.top = look.top + 'px'; f.e.style.height = high() + 'px'; measure(f); paint(f); f.e.classList.add('in');
}
function measure(f) { const s = scroller(f), n = Math.max(1, Math.ceil((s.scrollWidth - M() - 4) / W)); f.pages = n; let p = f.doc.getElementById('astra-end'); if (!p) { p = f.doc.createElementNS('http://www.w3.org/1999/xhtml', 'div'); p.id = 'astra-end'; p.setAttribute('style', 'position:absolute!important;top:0;width:1px;height:1px;visibility:hidden'); f.doc.documentElement.append(p); } p.style.left = (n * W - 1) + 'px'; f.page = Math.min(f.page, n - 1); if (f.last) f.page = n - 1; s.scrollLeft = f.page * W; }
const place = (f, dx) => { f.e.style.transform = `translate3d(${(f.i - cur) * W + dx}px,0,0)`; f.e.style.pointerEvents = f.i === cur ? 'auto' : 'none'; };
/** What is beside the chapter gets ready; what is far goes. */
function beside() {
    for (const k of [cur - 1, cur + 1]) { const f = frame(k); if (f) { f.last = k < cur; f.ready.then(() => { if (Math.abs(f.i - cur) === 1) { f.last = f.i < cur; f.page = f.last ? f.pages - 1 : 0; scroller(f).scrollLeft = f.page * W; } }); } }
    for (const [k, f] of frames) { if (Math.abs(k - cur) > 1) { f.e.remove(); frames.delete(k); } else place(f, 0); }
}
const now = () => frames.get(cur);
let late = 0;
function here(turned) {
    const f = now(); if (!f || !f.doc) return; say.i = cur; say.page = f.page; say.pages = f.pages; say.c = letter(f); const t = sizes.reduce((a, b) => a + b, 0); say.all = t ? Math.min(1, (sizes.slice(0, cur).reduce((a, b) => a + b, 0) + (sizes[cur] || 0) * (f.pages > 1 ? f.page / (f.pages - 1) * (cur === book.length - 1 ? 1 : .999) : cur === book.length - 1 ? 1 : 0)) / t) : (cur + f.page / f.pages) / book.length;
    let n = ''; for (const x of toc) { if (x.i > cur) break; if (x.i === cur && x.id) { const e = f.doc.getElementById(x.id); if (e && pageOf(f, e.getBoundingClientRect().left + 1) > f.page) break; } n = x.name; } say.name = n; if (turned) say.turn++; tell();
}

// ---- leafing
let run = 0;
function glide(f, from, to, v, done) { const id = ++run, d = Math.abs(to - from), T = Math.max(170, Math.min(420, 260 + d * .25 - Math.abs(v) * 60)), t0 = performance.now(), step = t => { if (id !== run) return; const k = Math.min(1, (t - t0) / T), e = 1 - Math.pow(1 - k, 3.2); done.move(from + (to - from) * e); if (k < 1) requestAnimationFrame(step); else done.end(); }; requestAnimationFrame(step); }
function move(dx) { const f = now(); if (!f) return; const s = scroller(f), x = f.page * W - dx, most = (f.pages - 1) * W; if (x < 0 || x > most) { s.scrollLeft = x < 0 ? 0 : most; let o = x < 0 ? -x : most - x; const n = frames.get(cur + (o > 0 ? -1 : 1)); if (!n) o *= .28; for (const g of frames.values()) place(g, o); } else { s.scrollLeft = x; for (const g of frames.values()) place(g, 0); } }
function leaf(by, dx = 0, v = 0) {
    const f = now(); if (!f || !f.doc) return; const to = f.page + by; let go = by * -W; const n = by && (to < 0 || to >= f.pages) ? frames.get(cur + by) : null; if (by && (to < 0 || to >= f.pages) && !n) { go = 0; by = 0; if (v === 0 && dx === 0) { say.turn++; tell(); return; } }
    glide(f, dx, go, v, { move, end() { if (n) { cur += by; n.last = false; beside(); } else { f.page += by; scroller(f).scrollLeft = f.page * W; for (const g of frames.values()) place(g, 0); } here(true); } });
}
async function go(i, c = 0, id = '') { i = Math.max(0, Math.min(book.length - 1, i)); run++; const f = frame(i); await f.ready; cur = i; f.last = false; const e = id && f.doc.getElementById(id); f.page = e ? (scroller(f).scrollLeft = 0, pageOf(f, e.getBoundingClientRect().left + 1)) : c > 0 ? (scroller(f).scrollLeft = 0, pageAt(f, c)) : 0; scroller(f).scrollLeft = f.page * W; beside(); here(false); }

function hands(f) {
    const d = f.doc; let a = null; const chosen = () => { const s = d.getSelection(); return s && !s.isCollapsed && s.toString().trim() ? s : null; };
    d.addEventListener('contextmenu', e => { if (!chosen()) e.preventDefault(); }); d.addEventListener('dragstart', e => e.preventDefault());
    d.addEventListener('click', e => { const l = e.target.closest && e.target.closest('a'); if (!l) return; e.preventDefault(); });
    const down = (x, y) => { run++; a = { x, y, t: performance.now(), x1: x, t1: performance.now(), v: 0, on: false, sel: !!chosen() }; if (!a.sel) settle(); };
    const drag = (x, y) => { if (!a || a.sel) return false; const dx = x - a.x, dy = y - a.y; if (!a.on) { if (chosen()) { a.sel = true; return false; } if (Math.hypot(dx, dy) < 9) return false; if (Math.abs(dy) > Math.abs(dx) * 1.4) { a.sel = true; a.up = dy; return false; } a.on = true; a.x = x; return true; } const t = performance.now(); if (t > a.t1) a.v = .6 * a.v + .4 * (x - a.x1) / (t - a.t1); a.x1 = x; a.t1 = t; move(dx); return true; };
    const up = (x, y, el) => { const b = a; a = null; if (!b) return; if (b.on) { const dx = x - b.x, far = Math.abs(dx) > W * .32 || Math.abs(b.v) > .35 && Math.sign(b.v) === Math.sign(dx); leaf(far ? (dx < 0 ? 1 : -1) : 0, dx, b.v); return; } if (b.sel || performance.now() - b.t > 420 || chosen()) { if (b.sel && !b.up && Math.hypot(x - b.x, y - b.y) < 9 && chosen()) d.getSelection().removeAllRanges(); return; }
        const l = el && el.closest && el.closest('a'), h = l && (l.getAttribute('href') || l.getAttributeNS('http://www.w3.org/1999/xlink', 'href')); if (h) { if (/^[a-z]+:/i.test(h)) { say.out = h; say.tap++; tell(); return; } const t = at_(h, book[f.i]); if (t.i >= 0) { seen = [cur, letter(now())]; say.from = seen; go(t.i, 0, t.id); return; } }
        if (x < W * .24) leaf(-1); else if (x > W * .76) leaf(1); else { say.out = ''; say.tap++; tell(); } };
    d.addEventListener('touchstart', e => { if (e.touches.length === 1) down(e.touches[0].clientX, e.touches[0].clientY); else a = null; }, { passive: true });
    d.addEventListener('touchmove', e => { if (e.touches.length === 1 && drag(e.touches[0].clientX, e.touches[0].clientY)) e.preventDefault(); }, { passive: false });
    d.addEventListener('touchend', e => { const t = e.changedTouches[0]; up(t.clientX, t.clientY, e.target); }); d.addEventListener('touchcancel', () => { if (a && a.on) leaf(0, 0.01, 0); a = null; });
    // (a mouse too; what a finger did comes once more as one, a little later)
    let felt = 0; const mouse = f => e => { if (performance.now() - felt > 900) f(e); }; d.addEventListener('touchend', () => { felt = performance.now(); });
    d.addEventListener('mousedown', mouse(e => down(e.clientX, e.clientY))); d.addEventListener('mousemove', mouse(e => e.buttons && drag(e.clientX, e.clientY))); d.addEventListener('mouseup', mouse(e => up(e.clientX, e.clientY, e.target)));
    d.addEventListener('selectionchange', () => { clearTimeout(late); late = setTimeout(() => { const s = chosen(); if (!s) { if (say.sel) { say.sel = null; tell(); } return; } const r = s.getRangeAt(0), x = count(d, r.startContainer, r.startOffset), y = count(d, r.endContainer, r.endOffset), b = r.getBoundingClientRect(); say.sel = { i: f.i, a: x, b: y, text: s.toString().trim().slice(0, 600), y: Math.round(b.top + look.top), y1: Math.round(b.bottom + look.top) }; tell(); }, 180); });
    f.doc.addEventListener('scroll', () => { const s = scroller(f); if (f.i === cur && !a && run === still && s.scrollLeft % W) s.scrollLeft = f.page * W; });
}
let still = 0; const settle = () => { const f = now(); if (f && f.doc) { scroller(f).scrollLeft = f.page * W; for (const g of frames.values()) place(g, 0); } };
function paint(f, found) {
    const w = f.doc.defaultView; if (!w.CSS || !w.CSS.highlights) return; const by = {}; for (const m of marks) if (m.i === f.i) (by[m.hue || 'kept'] ||= []).push(range(f.doc, m.a, m.b)); for (const k of ['kept', 'green', 'blue', 'pink']) if (by[k]) w.CSS.highlights.set(k, new w.Highlight(...by[k])); else w.CSS.highlights.delete(k);
    if (found) w.CSS.highlights.set('found', new w.Highlight(range(f.doc, ...found))); else w.CSS.highlights.delete('found');
}

// ---- the words of all chapters: for looking something up, and for how far one is
async function read(i) { if (texts[i] != null) return texts[i]; const s = await (await fetch(link(book[i]))).text(), d = new DOMParser().parseFromString(s, /<\?xml|xmlns=/.test(s.slice(0, 600)) ? 'application/xhtml+xml' : 'text/html'); let t = ''; if (d.body) { const w = walk(d); let x; while ((x = w.nextNode())) t += x.data; } return (texts[i] = t); }
async function weigh() { const l = []; for (let i = 0; i < book.length; i++) { try { l[i] = (await read(i)).length + 40; } catch { l[i] = 40; } } sizes = l; here(false); }

const again = async () => { const f = now(); if (!f || !f.doc) return; const c = letter(f); for (const g of frames.values()) if (g.doc) dress(g); scroller(f).scrollLeft = 0; f.page = c ? pageAt(f, c) : 0; scroller(f).scrollLeft = f.page * W; beside(); here(false); };
window.A = {
    go: (i, c, id) => { go(i, c, id || ''); }, leaf, toc: () => toc.map(x => ({ name: x.name, deep: x.deep, i: x.i, id: x.id })),
    look: async o => { Object.assign(look, o); $.documentElement.style.setProperty('--ground', look.ground); await again(); },
    /** to a part of the whole book, 0 to 1 */
    part: p => { const t = sizes.reduce((a, b) => a + b, 0); if (!t) return go(Math.floor(p * book.length)); let x = p * t, i = 0; while (i < book.length - 1 && x >= sizes[i]) x -= sizes[i++]; go(i, Math.max(0, Math.min(sizes[i] - 41, Math.round(x)))); },
    where: p => { const t = sizes.reduce((a, b) => a + b, 0); if (!t) return ''; let x = p * t, i = 0; while (i < book.length - 1 && x >= sizes[i]) x -= sizes[i++]; let n = ''; for (const y of toc) { if (y.i > i) break; n = y.name; } return n; },
    marks: l => { marks = l; for (const f of frames.values()) if (f.doc) paint(f); }, free: () => { for (const f of frames.values()) if (f.doc) f.doc.getSelection().removeAllRanges(); },
    find: async s => { const w = s.toLowerCase(), o = []; for (let i = 0; i < book.length && o.length < 80; i++) { const t = await read(i), l = t.toLowerCase(); let k = -1; while (o.length < 80 && (k = l.indexOf(w, k + 1)) >= 0) o.push({ i, a: k, b: k + s.length, l: t.slice(Math.max(0, k - 34), k).replace(/\s+/g, ' '), m: t.slice(k, k + s.length), r: t.slice(k + s.length, k + s.length + 60).replace(/\s+/g, ' ') }); } say.found = o.length; A.hits = o; tell(); },
    hits: [], show: async (i, a, b) => { await go(i, a); const f = now(); paint(f, [a, b]); }, back: () => { if (seen) { const s = seen; seen = null; say.from = null; go(...s); } },
};
addEventListener('resize', () => { if (innerWidth === W && busy) return; W = innerWidth; again(); });
$.documentElement.style.setProperty('--ground', look.ground);
(async () => { try { await open(); const p = (q.get('at') || '0,0').split(',').map(Number); await go(p[0] || 0, p[1] || 0); say.ready = true; say.chapters = book.length; tell(); await weigh(); } catch (e) { console.warn(e); say.wrong = 'open'; tell(); } })();
