(function () {
  // Halo Reader: a calm, distraction-free copy of the article on this page. Run again (or press Esc) to leave.
  var HOST_ID = 'halo-reader-host';
  var old = document.getElementById(HOST_ID);
  if (old) { old.__close && old.__close(); return 'off'; }

  function meta(sel) { var m = document.querySelector(sel); return m ? (m.getAttribute('content') || '').trim() : ''; }
  function textLen(el) { return (el.innerText || el.textContent || '').trim().length; }

  // 1. find the article: the candidate holding the most paragraph text
  var BAD = 'script,style,noscript,iframe,object,embed,form,input,select,textarea,button,nav,aside,footer,dialog,' +
    '[role=navigation],[role=banner],[role=complementary],[role=search],[aria-hidden=true],[hidden],' +
    '.ad,.ads,.advert,.advertisement,.sponsored,[class*="share"],[class*="social"],[class*="newsletter"],[class*="subscribe"],' +
    '[class*="related"],[class*="recommend"],[class*="comments"],[class*="sidebar"],[class*="promo"],[id*="comments"],[id*="sidebar"]';
  function score(el) {
    var s = 0, ps = el.querySelectorAll('p');
    for (var i = 0; i < ps.length; i++) {
      var p = ps[i];
      if (p.closest(BAD)) continue;
      var n = textLen(p);
      if (n > 60) s += n + 40;
    }
    return s;
  }
  var cands = Array.prototype.slice.call(document.querySelectorAll(
    'article, [itemprop=articleBody], main, [role=main], .post-content, .entry-content, .article-body, .article-content, .story-body, #content, #main, section, div'));
  var best = null, bestScore = 0;
  for (var i = 0; i < cands.length && i < 1500; i++) {
    var sc = score(cands[i]);
    // prefer the tighter container when scores are close (a wrapper holds the same paragraphs plus more)
    if (sc > bestScore * 1.08 || (sc >= bestScore * 0.98 && best && best.contains(cands[i]) && sc > 0)) { best = cands[i]; bestScore = sc; }
  }
  if (!best || bestScore < 400) {
    var t = document.createElement('div');
    t.textContent = 'Halo Reader couldn\u2019t find an article on this page.';
    t.style.cssText = 'position:fixed;left:50%;bottom:28px;transform:translateX(-50%);z-index:2147483647;background:#1c1c24;color:#f4f4f6;font:14px system-ui,sans-serif;padding:11px 16px;border-radius:10px;box-shadow:0 8px 30px rgba(0,0,0,.35)';
    document.documentElement.appendChild(t);
    setTimeout(function () { t.remove(); }, 2600);
    return 'none';
  }

  // 2. clean a copy
  var root = best.cloneNode(true);
  Array.prototype.forEach.call(root.querySelectorAll(BAD), function (n) { n.remove(); });
  var KEEP = { A: ['href'], IMG: ['src', 'srcset', 'alt', 'width', 'height'], SOURCE: ['srcset', 'type', 'media'], TD: ['colspan', 'rowspan'], TH: ['colspan', 'rowspan'], OL: ['start'] };
  Array.prototype.forEach.call(root.querySelectorAll('*'), function (n) {
    var keep = KEEP[n.tagName] || [];
    Array.prototype.slice.call(n.attributes).forEach(function (a) { if (keep.indexOf(a.name) < 0) n.removeAttribute(a.name); });
    if (n.tagName === 'A') { try { n.setAttribute('href', new URL(n.getAttribute('href') || '', location.href).href); } catch (e) {} n.setAttribute('target', '_blank'); n.setAttribute('rel', 'noopener noreferrer'); }
    if (n.tagName === 'IMG') {
      var src = n.getAttribute('src') || '';
      try { n.setAttribute('src', new URL(src, location.href).href); } catch (e) {}
      n.setAttribute('loading', 'lazy');
    }
  });
  // lazy images keep their real address in data-*; look it up on the live copy
  var imgsLive = best.querySelectorAll('img'), imgsCopy = root.querySelectorAll('img');
  for (var j = 0; j < imgsLive.length && j < imgsCopy.length; j++) {
    var real = imgsLive[j].currentSrc || imgsLive[j].getAttribute('data-src') || imgsLive[j].getAttribute('data-lazy-src') || imgsLive[j].src;
    if (real) { try { imgsCopy[j].setAttribute('src', new URL(real, location.href).href); } catch (e) {} }
    if (imgsLive[j].naturalWidth && imgsLive[j].naturalWidth < 80) imgsCopy[j].remove();
  }
  Array.prototype.forEach.call(root.querySelectorAll('p,div,span,li,section,figure,h1,h2,h3,h4,h5,h6'), function (n) {
    if (!n.textContent.trim() && !n.querySelector('img,video,picture,table')) n.remove();
  });

  var title = meta('meta[property="og:title"]') || (document.querySelector('h1') || {}).textContent || document.title || '';
  title = title.trim().replace(/\s+/g, ' ');
  var by = meta('meta[name=author]') || meta('meta[property="article:author"]') || ((document.querySelector('[rel=author],.byline,[itemprop=author]') || {}).textContent || '').trim().replace(/\s+/g, ' ');
  if (by.length > 80) by = '';
  var site = meta('meta[property="og:site_name"]') || location.hostname.replace(/^www\./, '');
  var timeEl = document.querySelector('time[datetime]');
  var date = meta('meta[property="article:published_time"]') || (timeEl ? timeEl.getAttribute('datetime') : '') || '';
  var dateText = '';
  if (date) { var d = new Date(date); if (!isNaN(d)) dateText = d.toLocaleDateString(undefined, { year: 'numeric', month: 'long', day: 'numeric' }); }
  // the page's own headline repeats at the top of the copy: drop it
  // the byline is shown above the copy already
  if (by) {
    var seen = 0;
    Array.prototype.some.call(root.querySelectorAll('p,div,span,address'), function (n) {
      if (++seen > 8) return true;
      var t = n.textContent.trim().replace(/\s+/g, ' ');
      if (t && t.length <= by.length + 4 && (t === by || t.replace(/^by\s+/i, '') === by.replace(/^by\s+/i, ''))) { n.remove(); return true; }
      return false;
    });
  }
  var first = root.querySelector('h1');
  if (first && first.textContent.trim().replace(/\s+/g, ' ') === title) first.remove();
  var words = (root.textContent || '').trim().split(/\s+/).length;
  var mins = Math.max(1, Math.round(words / 220));

  // 3. show it in an isolated overlay (shadow DOM: the page's styles can't touch it, ours can't leak)
  var host = document.createElement('div');
  host.id = HOST_ID;
  host.style.cssText = 'all:initial;position:fixed;inset:0;z-index:2147483647;';
  var sh = host.attachShadow({ mode: 'closed' });
  var prefs = { theme: '', size: 20 };
  try { prefs = Object.assign(prefs, JSON.parse(localStorage.getItem('halo-reader') || '{}')); } catch (e) {}
  if (!prefs.theme) prefs.theme = matchMedia('(prefers-color-scheme: dark)').matches ? 'dark' : 'light';

  var css = ':host{all:initial}' +
    '.wrap{position:absolute;inset:0;overflow:auto;background:var(--bg);color:var(--fg);font-family:Charter,"Iowan Old Style","Georgia","Cambria",serif;-webkit-font-smoothing:antialiased}' +
    '.wrap.light{--bg:#fbfbfa;--fg:#222226;--dim:#6b6b73;--line:rgba(0,0,0,.1);--link:#3b5bdb;--chip:rgba(0,0,0,.06)}' +
    '.wrap.sepia{--bg:#f4ecd8;--fg:#3b3226;--dim:#7a6c58;--line:rgba(60,40,10,.15);--link:#9c4a1a;--chip:rgba(60,40,10,.08)}' +
    '.wrap.dark{--bg:#15151a;--fg:#dcdce2;--dim:#8d8d99;--line:rgba(255,255,255,.12);--link:#a5b4fc;--chip:rgba(255,255,255,.08)}' +
    '.bar{position:sticky;top:0;z-index:2;display:flex;align-items:center;gap:6px;padding:10px 18px;background:color-mix(in srgb,var(--bg) 88%,transparent);backdrop-filter:blur(14px);border-bottom:1px solid var(--line);font:13px system-ui,"Segoe UI",sans-serif;color:var(--dim)}' +
    '.bar b{color:var(--fg);font-weight:600;margin-right:auto;display:flex;align-items:center;gap:8px}' +
    '.ring{width:14px;height:14px;border-radius:50%;border:3px solid transparent;background:conic-gradient(from 210deg,#ffd9a0,#ffb3c7,#c4b5ff,#9fd8ff,#ffd9a0) border-box;-webkit-mask:linear-gradient(#000 0 0) padding-box,linear-gradient(#000 0 0);-webkit-mask-composite:xor;mask-composite:exclude}' +
    '.bar button{font:inherit;color:var(--fg);background:var(--chip);border:0;border-radius:8px;padding:6px 10px;cursor:pointer}' +
    '.bar button:hover{background:var(--line)}' +
    '.bar button.on{outline:2px solid var(--link)}' +
    '.page{max-width:680px;margin:0 auto;padding:56px 24px 120px;font-size:var(--size);line-height:1.7}' +
    'h1.t{font-size:1.9em;line-height:1.15;letter-spacing:-.015em;margin:0 0 .35em;font-weight:700}' +
    '.meta{font:14px system-ui,"Segoe UI",sans-serif;color:var(--dim);margin-bottom:2.2em;padding-bottom:1.4em;border-bottom:1px solid var(--line)}' +
    '.body :is(h1,h2,h3,h4){line-height:1.25;margin:1.8em 0 .5em;letter-spacing:-.01em}' +
    'article h2{font-size:1.4em}article h3{font-size:1.2em}' +
    'p{margin:0 0 1.1em}a{color:var(--link)}' +
    'img,video,picture,svg{max-width:100%;height:auto;border-radius:6px}figure{margin:1.6em 0}figcaption{font:13px system-ui,sans-serif;color:var(--dim);margin-top:.5em}' +
    'blockquote{margin:1.4em 0;padding:.1em 0 .1em 1.1em;border-left:3px solid var(--link);color:var(--dim);font-style:italic}' +
    'pre,code{font:.85em Consolas,"Cascadia Code",monospace;background:var(--chip);border-radius:6px}pre{padding:14px 16px;overflow:auto}code{padding:.1em .35em}pre code{padding:0;background:none}' +
    'table{border-collapse:collapse;max-width:100%;display:block;overflow:auto;font:15px system-ui,sans-serif}td,th{border:1px solid var(--line);padding:6px 10px}' +
    'ul,ol{padding-left:1.4em;margin:0 0 1.1em}li{margin:.3em 0}hr{border:0;border-top:1px solid var(--line);margin:2em 0}';

  var wrap = document.createElement('div');
  wrap.className = 'wrap ' + prefs.theme;
  var style = document.createElement('style'); style.textContent = css; sh.appendChild(style);
  wrap.innerHTML = '<div class="bar"><b><span class="ring"></span>Reader</b>' +
    '<button data-a="smaller" title="Smaller text">A\u2212</button><button data-a="bigger" title="Larger text">A+</button>' +
    '<button data-a="light">Light</button><button data-a="sepia">Sepia</button><button data-a="dark">Dark</button>' +
    '<button data-a="close" title="Close (Esc)">Done</button></div>' +
    '<div class="page"><h1 class="t"></h1><div class="meta"></div><div class="body"></div></div>';
  wrap.querySelector('.t').textContent = title;
  wrap.querySelector('.meta').textContent = [by, site, dateText, mins + ' min read'].filter(Boolean).join(' \u00b7 ');
  wrap.querySelector('.body').appendChild(root);
  sh.appendChild(wrap);

  function apply() {
    wrap.className = 'wrap ' + prefs.theme;
    wrap.style.setProperty('--size', prefs.size + 'px');
    ['light', 'sepia', 'dark'].forEach(function (t) { var b = wrap.querySelector('[data-a=' + t + ']'); b.classList.toggle('on', prefs.theme === t); });
    try { localStorage.setItem('halo-reader', JSON.stringify(prefs)); } catch (e) {}
  }
  var prevOverflow = document.documentElement.style.overflow;
  function close() {
    document.removeEventListener('keydown', onkey, true);
    document.documentElement.style.overflow = prevOverflow;
    host.remove();
  }
  function onkey(e) { if (e.key === 'Escape') { e.preventDefault(); e.stopPropagation(); close(); } }
  wrap.addEventListener('click', function (e) {
    var b = e.target.closest('[data-a]'); if (!b) return;
    var a = b.getAttribute('data-a');
    if (a === 'close') return close();
    if (a === 'bigger') prefs.size = Math.min(32, prefs.size + 2);
    else if (a === 'smaller') prefs.size = Math.max(14, prefs.size - 2);
    else prefs.theme = a;
    apply();
  });
  host.__close = close;
  document.addEventListener('keydown', onkey, true);
  document.documentElement.style.overflow = 'hidden';
  document.documentElement.appendChild(host);
  apply();
  wrap.focus();
  return 'on';
})()
