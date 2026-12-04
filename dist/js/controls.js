/* Custom controls as Voodoo.js directives. None of them uses a native
   select, range, checkbox or radio: each one renders its own markup and
   follows the WAI-ARIA authoring practices for its role.

   Bindings use the { obj, key } shape: the directive writes obj[key], and
   obj is a reactive object from the store, so the page updates itself. */
(function () {
  'use strict';
  var VK = window.VK;
  var SVGNS = 'http://www.w3.org/2000/svg';

  function icon(name, cls) {
    var s = document.createElementNS(SVGNS, 'svg');
    s.setAttribute('class', 'i ' + (cls || ''));
    s.setAttribute('aria-hidden', 'true');
    var u = document.createElementNS(SVGNS, 'use');
    u.setAttribute('href', '#gf-' + name);
    s.appendChild(u);
    return s;
  }
  VK.icon = icon;

  var seq = 0;

  // Listbox select ------------------------------------------------------------
  function buildSelect(el) {
    var id = 'vks' + seq++;
    el.classList.add('vk-select');
    var btn = document.createElement('button');
    btn.type = 'button';
    btn.className = 'vk-select-btn';
    btn.setAttribute('aria-haspopup', 'listbox');
    btn.setAttribute('aria-expanded', 'false');
    btn.id = id + 'b';
    var label = document.createElement('span');
    btn.appendChild(label);
    btn.appendChild(icon('chevron-down', 'sm'));
    var list = document.createElement('ul');
    list.className = 'vk-listbox';
    list.setAttribute('role', 'listbox');
    list.tabIndex = -1;
    list.id = id + 'l';
    list.hidden = true;
    btn.setAttribute('aria-controls', list.id);
    el.appendChild(btn);
    el.appendChild(list);
    var st = { el: el, btn: btn, label: label, list: list, id: id, active: 0, spec: null, typed: '', typedAt: 0 };

    function opts() { return (st.spec && st.spec.options) || []; }
    function current() { return st.spec ? st.spec.obj[st.spec.key] : undefined; }
    function paint() {
      list.querySelectorAll('li').forEach(function (li, i) {
        li.classList.toggle('active', i === st.active);
        if (i === st.active) { list.setAttribute('aria-activedescendant', li.id); li.scrollIntoView({ block: 'nearest' }); }
      });
    }
    function open() {
      if (!list.hidden) return;
      var o = opts();
      st.active = Math.max(0, o.findIndex(function (x) { return x.value === current(); }));
      list.hidden = false;
      btn.setAttribute('aria-expanded', 'true');
      var r = el.getBoundingClientRect();
      list.classList.toggle('up', window.innerHeight - r.bottom < 240 && r.top > 260);
      list.classList.toggle('right', r.left + 220 > window.innerWidth);
      paint();
      list.focus();
      document.addEventListener('pointerdown', outside, true);
    }
    function close(focusBtn) {
      if (list.hidden) return;
      list.hidden = true;
      btn.setAttribute('aria-expanded', 'false');
      document.removeEventListener('pointerdown', outside, true);
      if (focusBtn) btn.focus();
    }
    function outside(e) { if (!el.contains(e.target)) close(false); }
    function choose(i) {
      var o = opts()[i];
      if (!o) return;
      st.spec.obj[st.spec.key] = o.value;
      if (st.spec.change) st.spec.change(o.value);
      close(true);
    }
    btn.addEventListener('click', function () { if (list.hidden) open(); else close(true); });
    btn.addEventListener('keydown', function (e) {
      if (e.key === 'ArrowDown' || e.key === 'ArrowUp' || e.key === 'Enter' || e.key === ' ') { e.preventDefault(); open(); }
    });
    list.addEventListener('keydown', function (e) {
      var n = opts().length;
      if (e.key === 'ArrowDown') { e.preventDefault(); st.active = Math.min(n - 1, st.active + 1); paint(); }
      else if (e.key === 'ArrowUp') { e.preventDefault(); st.active = Math.max(0, st.active - 1); paint(); }
      else if (e.key === 'Home') { e.preventDefault(); st.active = 0; paint(); }
      else if (e.key === 'End') { e.preventDefault(); st.active = n - 1; paint(); }
      else if (e.key === 'Enter' || e.key === ' ') { e.preventDefault(); choose(st.active); }
      else if (e.key === 'Escape') { e.preventDefault(); e.stopPropagation(); close(true); }
      else if (e.key === 'Tab') { close(false); }
      else if (e.key.length === 1) {
        var nowT = Date.now();
        st.typed = (nowT - st.typedAt > 700 ? '' : st.typed) + e.key.toLowerCase();
        st.typedAt = nowT;
        var hit = opts().findIndex(function (o) { return String(o.label).toLowerCase().indexOf(st.typed) === 0; });
        if (hit >= 0) { st.active = hit; paint(); }
      }
    });
    list.addEventListener('click', function (e) {
      var li = e.target.closest('li');
      if (li) choose(Number(li.dataset.i));
    });
    list.addEventListener('mousemove', function (e) {
      var li = e.target.closest('li');
      if (li && Number(li.dataset.i) !== st.active) { st.active = Number(li.dataset.i); paint(); }
    });
    return st;
  }
  function updateSelect(st, spec) {
    st.spec = spec;
    var cur = spec.obj ? spec.obj[spec.key] : undefined;
    var o = spec.options || [];
    var sel = o.find(function (x) { return x.value === cur; });
    st.label.textContent = sel ? sel.label : spec.placeholder || '';
    if (spec.label) st.btn.setAttribute('aria-label', spec.label + ': ' + (sel ? sel.label : ''));
    st.el.classList.toggle('sm', !!spec.small);
    st.el.classList.toggle('block', !!spec.block);
    st.list.innerHTML = '';
    o.forEach(function (x, i) {
      var li = document.createElement('li');
      li.setAttribute('role', 'option');
      li.id = st.id + 'o' + i;
      li.dataset.i = i;
      li.setAttribute('aria-selected', x.value === cur ? 'true' : 'false');
      if (x.icon) li.appendChild(icon(x.icon, 'sm'));
      li.appendChild(document.createTextNode(x.label));
      st.list.appendChild(li);
    });
  }

  // Slider ----------------------------------------------------------------------
  function buildSlider(el) {
    el.classList.add('vk-slider');
    el.setAttribute('role', 'slider');
    el.tabIndex = 0;
    el.innerHTML = '<div class="vk-slider-track"><div class="vk-slider-ticks"></div><div class="vk-slider-fill"></div></div><div class="vk-slider-marker" hidden></div><div class="vk-slider-thumb"></div>';
    var st = { el: el, spec: null, fill: el.querySelector('.vk-slider-fill'), thumb: el.querySelector('.vk-slider-thumb'), marker: el.querySelector('.vk-slider-marker') };
    function value() { return Number(st.spec.obj[st.spec.key]); }
    function set(v) {
      var s = st.spec;
      if (s.disabled) return;
      var step = s.step || 1;
      v = Math.round((VK.clamp(v, s.min, s.max) - s.min) / step) * step + s.min;
      v = Number(v.toFixed(6));
      if (v !== value()) {
        s.obj[s.key] = v;
        if (s.change) s.change(v);
      }
    }
    function fromX(x) {
      var r = el.getBoundingClientRect();
      var s = st.spec;
      return s.min + VK.clamp((x - r.left) / r.width, 0, 1) * (s.max - s.min);
    }
    el.addEventListener('pointerdown', function (e) {
      if (st.spec.disabled) return;
      el.setPointerCapture(e.pointerId);
      set(fromX(e.clientX));
      el.focus();
      var move = function (ev) { set(fromX(ev.clientX)); };
      var up = function () { el.removeEventListener('pointermove', move); el.removeEventListener('pointerup', up); };
      el.addEventListener('pointermove', move);
      el.addEventListener('pointerup', up);
    });
    el.addEventListener('keydown', function (e) {
      var s = st.spec;
      var step = s.step || 1;
      var big = Math.max(step, (s.max - s.min) / 10);
      var v = value();
      var k = e.key;
      if (k === 'ArrowRight' || k === 'ArrowUp') v += step;
      else if (k === 'ArrowLeft' || k === 'ArrowDown') v -= step;
      else if (k === 'PageUp') v += big;
      else if (k === 'PageDown') v -= big;
      else if (k === 'Home') v = s.min;
      else if (k === 'End') v = s.max;
      else return;
      e.preventDefault();
      set(v);
    });
    return st;
  }
  function updateSlider(st, spec) {
    st.spec = spec;
    var v = Number(spec.obj[spec.key]);
    var f = (v - spec.min) / (spec.max - spec.min);
    st.fill.style.width = f * 100 + '%';
    st.thumb.style.left = f * 100 + '%';
    var el = st.el;
    el.setAttribute('aria-valuemin', spec.min);
    el.setAttribute('aria-valuemax', spec.max);
    el.setAttribute('aria-valuenow', v);
    el.setAttribute('aria-valuetext', spec.text || String(v));
    if (spec.label) el.setAttribute('aria-label', spec.label);
    el.setAttribute('aria-disabled', spec.disabled ? 'true' : 'false');
    el.tabIndex = spec.disabled ? -1 : 0;
    if (spec.marker !== undefined && spec.marker !== null) {
      st.marker.hidden = false;
      st.marker.style.left = ((spec.marker - spec.min) / (spec.max - spec.min)) * 100 + '%';
      st.marker.title = spec.markerLabel || '';
    } else st.marker.hidden = true;
  }

  // Scrubber for timelines (role slider over a chart) ---------------------------
  function buildScrub(el) {
    el.setAttribute('role', 'slider');
    el.tabIndex = 0;
    var st = { el: el, spec: null };
    function fromX(x) {
      var r = el.getBoundingClientRect();
      var s = st.spec;
      var padL = s.padL || 0;
      var padR = s.padR || 0;
      return VK.clamp((x - r.left - padL) / Math.max(1, r.width - padL - padR), 0, 1) * s.max;
    }
    function set(v) {
      var s = st.spec;
      s.obj[s.key] = Math.round(VK.clamp(v, 0, s.max));
      if (s.change) s.change();
    }
    el.addEventListener('pointerdown', function (e) {
      el.setPointerCapture(e.pointerId);
      set(fromX(e.clientX));
      var move = function (ev) { set(fromX(ev.clientX)); };
      var up = function () { el.removeEventListener('pointermove', move); el.removeEventListener('pointerup', up); };
      el.addEventListener('pointermove', move);
      el.addEventListener('pointerup', up);
    });
    el.addEventListener('keydown', function (e) {
      var s = st.spec;
      var v = Number(s.obj[s.key]);
      var step = s.step || 100;
      if (e.key === 'ArrowRight') v += step;
      else if (e.key === 'ArrowLeft') v -= step;
      else if (e.key === 'PageUp') v += step * 10;
      else if (e.key === 'PageDown') v -= step * 10;
      else if (e.key === 'Home') v = 0;
      else if (e.key === 'End') v = s.max;
      else return;
      e.preventDefault();
      set(v);
    });
    return st;
  }

  // Roving focus for radiogroup and tablist: arrows move and activate.
  function roving(el) {
    el.addEventListener('keydown', function (e) {
      var items = Array.prototype.slice.call(el.querySelectorAll(':scope > [role=radio], :scope > [role=tab], :scope > [role=option]'));
      var i = items.indexOf(document.activeElement);
      if (i < 0) return;
      var n = i;
      if (e.key === 'ArrowRight' || e.key === 'ArrowDown') n = (i + 1) % items.length;
      else if (e.key === 'ArrowLeft' || e.key === 'ArrowUp') n = (i - 1 + items.length) % items.length;
      else if (e.key === 'Home') n = 0;
      else if (e.key === 'End') n = items.length - 1;
      else return;
      e.preventDefault();
      items[n].focus();
      if (items[n].getAttribute('role') !== 'option') items[n].click();
    });
  }
  function rovingTabindex(el) {
    var items = el.querySelectorAll(':scope > [role=radio], :scope > [role=tab]');
    var any = false;
    items.forEach(function (it) {
      var on = it.getAttribute('aria-checked') === 'true' || it.getAttribute('aria-selected') === 'true';
      it.tabIndex = on ? 0 : -1;
      if (on) any = true;
    });
    if (!any && items[0]) items[0].tabIndex = 0;
  }

  // One time code inputs: auto advance, backspace and paste.
  function otp(el) {
    var inputs = function () { return Array.prototype.slice.call(el.querySelectorAll('input')); };
    el.addEventListener('input', function (e) {
      var list = inputs();
      var i = list.indexOf(e.target);
      e.target.value = e.target.value.replace(/\D/g, '').slice(-1);
      if (e.target.value && list[i + 1]) list[i + 1].focus();
      el.dispatchEvent(new CustomEvent('otp', { detail: list.map(function (x) { return x.value; }).join('') }));
    });
    el.addEventListener('keydown', function (e) {
      var list = inputs();
      var i = list.indexOf(e.target);
      if (e.key === 'Backspace' && !e.target.value && list[i - 1]) { list[i - 1].focus(); list[i - 1].value = ''; }
      if (e.key === 'ArrowLeft' && list[i - 1]) list[i - 1].focus();
      if (e.key === 'ArrowRight' && list[i + 1]) list[i + 1].focus();
    });
    el.addEventListener('paste', function (e) {
      var text = (e.clipboardData || window.clipboardData).getData('text').replace(/\D/g, '').slice(0, 6);
      if (!text) return;
      e.preventDefault();
      var list = inputs();
      list.forEach(function (x, i) { x.value = text[i] || ''; });
      (list[Math.min(text.length, list.length - 1)] || list[0]).focus();
      el.dispatchEvent(new CustomEvent('otp', { detail: text }));
    });
  }

  // Focus trap for dialogs.
  function trap(el) {
    var prev = document.activeElement;
    var sel = 'button:not([disabled]), [href], input:not([disabled]), textarea, [tabindex]:not([tabindex="-1"])';
    setTimeout(function () {
      var first = el.querySelector('[data-autofocus]') || el.querySelector('input, textarea') || el.querySelector(sel);
      if (first) first.focus();
    }, 120);
    el.addEventListener('keydown', function (e) {
      if (e.key !== 'Tab') return;
      var f = Array.prototype.slice.call(el.querySelectorAll(sel)).filter(function (x) { return x.offsetParent !== null; });
      if (!f.length) return;
      if (e.shiftKey && document.activeElement === f[0]) { e.preventDefault(); f[f.length - 1].focus(); }
      else if (!e.shiftKey && document.activeElement === f[f.length - 1]) { e.preventDefault(); f[0].focus(); }
    });
    el.__restore = prev;
  }

  // Animated number: counts from the previous value to the new one.
  function count(el, spec, old) {
    var to = Number(spec.v);
    var fmt = spec.fmt || function (x) { return VK.num(x, spec.d || 0); };
    var from = old && !isNaN(Number(old.v)) ? Number(old.v) : 0;
    if (el.__raf) cancelAnimationFrame(el.__raf);
    if (VK.reducedMotion() || from === to) { el.textContent = fmt(to); return; }
    var t0 = performance.now();
    var dur = spec.dur || 900;
    var stepFn = function (t) {
      var k = Math.min(1, (t - t0) / dur);
      var e = 1 - Math.pow(1 - k, 3);
      el.textContent = fmt(from + (to - from) * e);
      if (k < 1) el.__raf = requestAnimationFrame(stepFn);
    };
    el.__raf = requestAnimationFrame(stepFn);
  }

  VK.registerControls = function (V) {
    V.directive('select', {
      mounted: function (el, b) { el.__st = buildSelect(el); updateSelect(el.__st, b.value); },
      updated: function (el, b) { updateSelect(el.__st, b.value); }
    });
    V.directive('slider', {
      mounted: function (el, b) { el.__st = buildSlider(el); updateSlider(el.__st, b.value); },
      updated: function (el, b) { updateSlider(el.__st, b.value); }
    });
    V.directive('scrub', {
      mounted: function (el, b) { el.__st = buildScrub(el); el.__st.spec = b.value; },
      updated: function (el, b) { el.__st.spec = b.value; }
    });
    V.directive('roving', {
      mounted: function (el) { roving(el); rovingTabindex(el); if (window.MutationObserver) { el.__mo = new MutationObserver(function () { rovingTabindex(el); }); el.__mo.observe(el, { subtree: true, attributes: true, attributeFilter: ['aria-checked', 'aria-selected'], childList: true }); } },
      unmounted: function (el) { if (el.__mo) el.__mo.disconnect(); }
    });
    V.directive('otp', { mounted: function (el) { otp(el); } });
    V.directive('trap', {
      mounted: function (el) { trap(el); },
      unmounted: function (el) { if (el.__restore && el.__restore.focus) try { el.__restore.focus(); } catch (e) { /* gone */ } }
    });
    V.directive('count', {
      mounted: function (el, b) { count(el, b.value, null); },
      updated: function (el, b) { count(el, b.value, b.oldValue); }
    });
  };
})();
