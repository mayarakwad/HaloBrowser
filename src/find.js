(function () {
  // Halo find-in-page. Called as __haloFind(text, direction): direction 0 = (re)start, 1 = next, -1 = previous.
  // Returns "current|total". Matches are highlighted with the CSS Highlight API (nothing in the page is changed).
  var S = window.__haloFindState || (window.__haloFindState = { q: '', ranges: [], i: -1 });
  function clear() {
    try { CSS.highlights.delete('halo-find'); CSS.highlights.delete('halo-find-current'); } catch (e) {}
    var st = document.getElementById('halo-find-style'); if (st) st.remove();
    S.q = ''; S.ranges = []; S.i = -1;
  }
  function collect(q) {
    var out = [], needle = q.toLowerCase();
    var walker = document.createTreeWalker(document.body || document.documentElement, NodeFilter.SHOW_TEXT, {
      acceptNode: function (n) {
        var p = n.parentElement;
        if (!p || /^(SCRIPT|STYLE|NOSCRIPT|TEXTAREA|OPTION)$/.test(p.tagName)) return NodeFilter.FILTER_REJECT;
        if (!n.nodeValue || !n.nodeValue.trim()) return NodeFilter.FILTER_REJECT;
        var cs = p.getClientRects && p.getClientRects().length;
        return cs ? NodeFilter.FILTER_ACCEPT : NodeFilter.FILTER_REJECT;   // hidden text never matches
      }
    });
    var n;
    while ((n = walker.nextNode()) && out.length < 5000) {
      var text = n.nodeValue.toLowerCase(), at = 0, k;
      while ((k = text.indexOf(needle, at)) >= 0 && out.length < 5000) {
        var r = document.createRange(); r.setStart(n, k); r.setEnd(n, k + needle.length); out.push(r); at = k + needle.length;
      }
    }
    return out;
  }
  function paint() {
    if (!document.getElementById('halo-find-style')) {
      var st = document.createElement('style'); st.id = 'halo-find-style';
      st.textContent = '::highlight(halo-find){background:#ffe58a;color:#111}::highlight(halo-find-current){background:#ff9f43;color:#111}';
      (document.head || document.documentElement).appendChild(st);
    }
    try { CSS.highlights.set('halo-find', new Highlight(...S.ranges)); } catch (e) {}
    try {
      var cur = S.ranges[S.i];
      if (cur) {
        CSS.highlights.set('halo-find-current', new Highlight(cur));
        var el = cur.startContainer.parentElement;
        if (el && el.scrollIntoView) el.scrollIntoView({ block: 'center', inline: 'nearest' });
      }
    } catch (e) {}
  }
  window.__haloFind = function (q, dir) {
    q = String(q || '');
    if (!q) { clear(); return '0|0'; }
    if (q !== S.q || dir === 0) {
      S.q = q; S.ranges = collect(q); S.i = S.ranges.length ? 0 : -1;
    } else if (S.ranges.length) {
      S.i = (S.i + (dir < 0 ? -1 : 1) + S.ranges.length) % S.ranges.length;
    }
    paint();
    return (S.i + 1) + '|' + S.ranges.length;
  };
  window.__haloFindClear = clear;
})()
