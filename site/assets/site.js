/* valkyr site: Voodoo.js island factories and small page behaviors.
   Loaded with defer after Voodoo.js, so the factories are registered before
   Voodoo walks the page. Every control is a WAI-ARIA widget with keyboard
   support; nothing here is needed to read the content. */
(function () {
  'use strict';

  var doc = document;
  var root = doc.documentElement;
  var reduced = window.matchMedia && matchMedia('(prefers-reduced-motion: reduce)').matches;

  function store(k, v) {
    try {
      if (v === undefined) return localStorage.getItem(k);
      localStorage.setItem(k, v);
    } catch (e) {}
    return null;
  }

  function isDark() {
    return root.getAttribute('data-theme') !== 'light';
  }

  // Moves focus inside a group of role=radio or role=tab buttons and clicks
  // the new one (selection follows focus).
  function roveKey(e, selector) {
    var keys = ['ArrowRight', 'ArrowDown', 'ArrowLeft', 'ArrowUp', 'Home', 'End'];
    if (keys.indexOf(e.key) < 0) return;
    var group = e.currentTarget;
    var items = Array.prototype.slice.call(group.querySelectorAll(selector)).filter(function (b) {
      return !b.closest('[hidden]');
    });
    if (!items.length) return;
    var i = items.indexOf(doc.activeElement);
    if (i < 0) i = 0;
    var n = items.length;
    if (e.key === 'ArrowRight' || e.key === 'ArrowDown') i = (i + 1) % n;
    else if (e.key === 'ArrowLeft' || e.key === 'ArrowUp') i = (i - 1 + n) % n;
    else if (e.key === 'Home') i = 0;
    else i = n - 1;
    e.preventDefault();
    items[i].focus();
    items[i].click();
  }

  function segKey(e) {
    roveKey(e, '[role="radio"]');
  }
  function chipKey(e) {
    roveKey(e, '[role="radio"]');
  }

  // FAQ: arrows move between the question buttons (accordion pattern).
  function faqKey(e) {
    var keys = ['ArrowDown', 'ArrowUp', 'Home', 'End'];
    if (keys.indexOf(e.key) < 0 || !e.target.classList.contains('faq-btn')) return;
    var items = Array.prototype.slice.call(e.currentTarget.querySelectorAll('.faq-btn'));
    var i = items.indexOf(e.target);
    var n = items.length;
    if (e.key === 'ArrowDown') i = (i + 1) % n;
    else if (e.key === 'ArrowUp') i = (i - 1 + n) % n;
    else if (e.key === 'Home') i = 0;
    else i = n - 1;
    e.preventDefault();
    items[i].focus();
  }

  function copyText(text) {
    if (navigator.clipboard && window.isSecureContext) return navigator.clipboard.writeText(text);
    return new Promise(function (resolve, reject) {
      var ta = doc.createElement('textarea');
      ta.value = text;
      ta.setAttribute('readonly', '');
      ta.style.position = 'fixed';
      ta.style.opacity = '0';
      doc.body.appendChild(ta);
      ta.select();
      try {
        doc.execCommand('copy');
        resolve();
      } catch (err) {
        reject(err);
      }
      doc.body.removeChild(ta);
    });
  }

  var factories = {
    isDark: isDark,
    segKey: segKey,
    chipKey: chipKey,
    faqKey: faqKey,

    // Copy button. The text comes from data-text or the code window it sits in.
    copier: function () {
      return {
        done: false,
        copy: function (e) {
          var self = this;
          var btn = e.currentTarget;
          var text = btn.getAttribute('data-text');
          if (!text) {
            var fig = btn.closest('figure');
            var pre = fig && (fig.querySelector('[role="tabpanel"]:not([hidden]) pre') || fig.querySelector('pre'));
            if (pre) {
              var lines = pre.querySelectorAll('.ln');
              text = lines.length
                ? Array.prototype.map.call(lines, function (l) {
                    return l.textContent.replace(/\u00a0$/, '');
                  }).join('\n')
                : pre.textContent;
            }
          }
          if (!text) return;
          copyText(text.replace(/\s+$/, '')).then(function () {
            self.done = true;
            setTimeout(function () {
              self.done = false;
            }, 1800);
          });
        },
      };
    },

    // Tabs (code windows and screenshot gallery): automatic activation.
    tabs: function (n) {
      return {
        sel: 0,
        n: n,
        key: function (e) {
          roveKey(e, '[role="tab"]');
        },
      };
    },

    navMenu: function () {
      return {
        open: false,
        toggle: function () {
          this.open = !this.open;
        },
        close: function () {
          this.open = false;
        },
      };
    },

    // Language listbox: button plus a role=listbox popup.
    langMenu: function (current) {
      return {
        open: false,
        active: current,
        current: current,
        list: function () {
          return doc.getElementById('lang-list');
        },
        options: function () {
          return this.list().querySelectorAll('[role="option"]');
        },
        toggle: function () {
          if (this.open) this.close(true);
          else this.show();
        },
        show: function () {
          var self = this;
          this.active = this.current;
          this.open = true;
          setTimeout(function () {
            self.list().focus();
          }, 0);
        },
        close: function (focus) {
          if (!this.open) return;
          this.open = false;
          if (focus) doc.getElementById('lang-btn').focus();
        },
        pick: function (k) {
          var li = this.options()[k];
          if (!li) return;
          store('valkyr-lang', li.getAttribute('data-code'));
          location.href = li.getAttribute('data-href') + location.hash;
        },
        buttonKey: function (e) {
          if (e.key === 'ArrowDown' || e.key === 'ArrowUp') {
            e.preventDefault();
            this.show();
          }
        },
        listKey: function (e) {
          var n = this.options().length;
          if (e.key === 'ArrowDown') this.active = (this.active + 1) % n;
          else if (e.key === 'ArrowUp') this.active = (this.active - 1 + n) % n;
          else if (e.key === 'Home') this.active = 0;
          else if (e.key === 'End') this.active = n - 1;
          else if (e.key === 'Enter' || e.key === ' ') this.pick(this.active);
          else if (e.key === 'Escape') this.close(true);
          else if (e.key === 'Tab') this.close(false);
          else return;
          if (e.key !== 'Tab') e.preventDefault();
        },
      };
    },

    // Theme switch: role=switch, checked means dark.
    themeSwitch: function () {
      return {
        dark: isDark(),
        toggle: function () {
          var next = isDark() ? 'light' : 'dark';
          root.setAttribute('data-theme', next);
          root.style.colorScheme = next;
          store('valkyr-theme', next);
          this.dark = next === 'dark';
        },
      };
    },

    // Downloads hub: picks the archive or installer for the visitor's OS.
    downloads: function () {
      return {
        os: 'windows',
        assets: [],
        names: {},
        label: '',
        detected: '',
        init: function (el) {
          try {
            this.assets = JSON.parse(el.getAttribute('data-assets') || '[]');
            this.names = JSON.parse(el.getAttribute('data-os-names') || '{}');
          } catch (e) {}
          this.label = el.getAttribute('data-primary') || '';
          var ua = (navigator.userAgentData && navigator.userAgentData.platform) || navigator.platform || navigator.userAgent || '';
          var os = /win/i.test(ua) ? 'windows' : /mac|iphone|ipad/i.test(ua) ? 'macos' : /linux|android|x11|cros/i.test(ua) ? 'linux' : '';
          this.detected = os;
          if (os) this.os = os;
        },
        get primary() {
          var os = this.os;
          var list = this.assets.filter(function (a) {
            return a.os === os;
          });
          var arm = /arm|aarch64/i.test(navigator.userAgent) || os === 'macos';
          list.sort(function (a, b) {
            var ka = ({ setup: 0, installer: 2 }[a.kind] ?? 4) + ((a.arch === 'arm64') === arm ? 0 : 1);
            var kb = ({ setup: 0, installer: 2 }[b.kind] ?? 4) + ((b.arch === 'arm64') === arm ? 0 : 1);
            return ka - kb;
          });
          return list[0] || { url: 'https://github.com/kwy404/valkyr/releases/latest', n: '' };
        },
        get primaryText() {
          var p = this.primary;
          return (this.label || '{os}').replace('{os}', this.names[this.os] || this.os);
        },
        // The file name goes on its own line under the button, so long names never widen it.
        get primaryFile() {
          return this.primary.n || '';
        },
        get detectedText() {
          return this.detected ? (this.names[this.detected] || this.detected) : this.names.unknown || '';
        },
      };
    },

    // Threat radar: replays docs/data/demo.json on the SVG map.
    radar: function () {
      return {
        t: 0,
        duration: 50,
        speed: 1,
        playing: false,
        el: null,
        data: null,
        nodes: [],
        last: 0,
        fired: -1,
        get clock() {
          var s = this.t;
          var m = Math.floor(s / 60);
          var r = s - m * 60;
          return (m < 10 ? '0' : '') + m + ':' + (r < 10 ? '0' : '') + r.toFixed(1);
        },
        init: function (el) {
          var self = this;
          this.el = el;
          this.duration = parseFloat(el.getAttribute('data-duration')) || 50;
          this.nodes = Array.prototype.slice.call(el.querySelectorAll('.pl'));
          fetch(el.getAttribute('data-src'))
            .then(function (r) {
              return r.json();
            })
            .then(function (d) {
              self.data = d;
              el.classList.add('ready');
              self.draw();
              if (!reduced && 'IntersectionObserver' in window) {
                var io = new IntersectionObserver(function (es) {
                  if (es[0].isIntersecting) {
                    io.disconnect();
                    if (!self.playing && self.t === 0) self.toggle();
                  }
                }, { threshold: 0.35 });
                io.observe(el);
              }
            })
            .catch(function () {});
        },
        toggle: function () {
          if (!this.data) return;
          this.playing = !this.playing;
          if (this.playing) {
            if (this.t >= this.duration) this.seek(0);
            this.last = performance.now();
            this.loop();
          }
        },
        restart: function () {
          this.seek(0);
          if (!this.playing) this.toggle();
        },
        loop: function () {
          var self = this;
          if (!this.playing) return;
          requestAnimationFrame(function (now) {
            if (!self.playing) return;
            var dt = Math.min(0.1, (now - self.last) / 1000);
            self.last = now;
            var nt = self.t + dt * self.speed;
            if (nt >= self.duration) {
              nt = self.duration;
              self.playing = false;
            }
            self.t = nt;
            self.draw();
            self.loop();
          });
        },
        seek: function (s) {
          this.t = Math.max(0, Math.min(this.duration, s));
          this.fired = -1;
          var pops = this.el.querySelector('.radar-pops');
          if (pops) pops.textContent = '';
          this.draw(true);
        },
        frameAt: function (frames, s) {
          var lo = 0;
          var hi = frames.length - 1;
          if (s <= frames[0][0]) return frames[0];
          if (s >= frames[hi][0]) return frames[hi];
          while (hi - lo > 1) {
            var mid = (lo + hi) >> 1;
            if (frames[mid][0] <= s) lo = mid;
            else hi = mid;
          }
          var a = frames[lo];
          var b = frames[hi];
          var k = (s - a[0]) / (b[0] - a[0] || 1);
          var dy = b[3] - a[3];
          if (dy > 180) dy -= 360;
          if (dy < -180) dy += 360;
          return [s, a[1] + (b[1] - a[1]) * k, a[2] + (b[2] - a[2]) * k, a[3] + dy * k];
        },
        draw: function (silent) {
          var d = this.data;
          if (!d) return;
          var s = this.t;
          var flagged = {};
          var vs = d.verdicts;
          var lastIdx = -1;
          for (var i = 0; i < vs.length; i++) {
            if (vs[i].t <= s) {
              lastIdx = i;
              var a = vs[i].action;
              if (a !== 'None' && a !== 'Log') flagged[vs[i].player] = true;
            }
          }
          for (var p = 0; p < this.nodes.length; p++) {
            var g = this.nodes[p];
            var idx = +g.getAttribute('data-i');
            var f = this.frameAt(d.frames[idx], s);
            g.setAttribute('transform', 'translate(' + f[1].toFixed(2) + ' ' + (-f[2]).toFixed(2) + ')');
            var cone = g.firstElementChild;
            if (cone) cone.setAttribute('transform', 'rotate(' + f[3].toFixed(1) + ')');
            g.classList.toggle('flagged', !!flagged[d.players[idx].id]);
          }
          var items = this.el.querySelectorAll('.fv');
          var feed = this.el.querySelector('.feed');
          for (var j = 0; j < items.length; j++) {
            items[j].classList.toggle('past', j <= lastIdx);
            items[j].classList.toggle('now', j === lastIdx);
          }
          if (lastIdx !== this.fired) {
            if (!silent && lastIdx > this.fired) {
              for (var q = this.fired + 1; q <= lastIdx; q++) this.pop(vs[q]);
            }
            this.fired = lastIdx;
            if (lastIdx >= 0 && feed && items[lastIdx]) {
              feed.scrollTo({ top: items[lastIdx].offsetTop - feed.offsetTop - 8, behavior: reduced ? 'auto' : 'smooth' });
            }
          }
        },
        pop: function (v) {
          var d = this.data;
          var pops = this.el.querySelector('.radar-pops');
          if (!pops || v.action === 'None') return;
          var idx = -1;
          for (var i = 0; i < d.players.length; i++) if (d.players[i].id === v.player) idx = i;
          if (idx < 0) return;
          var f = this.frameAt(d.frames[idx], v.t);
          var div = doc.createElement('div');
          div.className = 'pop';
          div.style.left = ((f[1] + 35) / 70) * 100 + '%';
          div.style.top = ((-f[2] + 35) / 70) * 100 + '%';
          var b = doc.createElement('b');
          b.textContent = String(v.player);
          div.appendChild(b);
          div.appendChild(doc.createTextNode(v.rule));
          pops.appendChild(div);
          setTimeout(function () {
            if (div.parentNode) div.parentNode.removeChild(div);
          }, 2700);
        },
        sliderKey: function (e) {
          var step = { ArrowRight: 1, ArrowUp: 1, ArrowLeft: -1, ArrowDown: -1, PageUp: 5, PageDown: -5 }[e.key];
          if (e.key === 'Home') this.seek(0);
          else if (e.key === 'End') this.seek(this.duration);
          else if (step) this.seek(this.t + step);
          else return;
          e.preventDefault();
        },
        sliderDown: function (e) {
          var self = this;
          var el = e.currentTarget;
          var rect = el.getBoundingClientRect();
          var move = function (ev) {
            self.seek(((ev.clientX - rect.left) / rect.width) * self.duration);
          };
          var up = function () {
            el.removeEventListener('pointermove', move);
            el.removeEventListener('pointerup', up);
            el.removeEventListener('pointercancel', up);
          };
          try {
            el.setPointerCapture(e.pointerId);
          } catch (err) {}
          el.addEventListener('pointermove', move);
          el.addEventListener('pointerup', up);
          el.addEventListener('pointercancel', up);
          move(e);
          el.focus();
        },
      };
    },

    // Replay of the precomputed lanes: t runs from 0 to D seconds and a
    // curtain hides what has not happened yet. Starts fully revealed.
    mlReplay: function (D) {
      return {
        t: D,
        playing: false,
        get clock() {
          return this.t.toFixed(1) + ' s';
        },
        toggle: function () {
          var self = this;
          this.playing = !this.playing;
          if (!this.playing) return;
          // Plays only on an explicit click, so it runs with reduced motion too.
          if (this.t >= D) this.t = 0;
          var last = performance.now();
          var speed = D / 15; // whole match in 15 seconds
          var timer = setInterval(function () {
            var now = performance.now();
            if (!self.playing) return clearInterval(timer);
            self.t = Math.min(D, self.t + ((now - last) / 1000) * speed);
            last = now;
            if (self.t >= D) {
              self.playing = false;
              clearInterval(timer);
            }
          }, 33);
        },
      };
    },

    // Side by side clean and cheating replay from docs/data/ml-demo.json.
    // Reads either { clean: {...}, cheat: {...} } or { series: [a, b] },
    // each with a score array (0..1) over time.
    mlDemo: function () {
      return {
        playing: false,
        el: null,
        lanes: [],
        k: 0,
        init: function (el) {
          var self = this;
          this.el = el;
          fetch(el.getAttribute('data-src'))
            .then(function (r) {
              return r.json();
            })
            .then(function (d) {
              var arr = d.series || [d.clean, d.cheat] || [];
              if (!arr[0] && d.players) arr = d.players;
              self.lanes = arr.filter(Boolean).map(function (x) {
                return (x.scores || x.score || x.values || []).map(Number);
              });
              self.k = 0;
              self.paint();
            })
            .catch(function () {});
        },
        toggle: function () {
          this.playing = !this.playing;
          if (this.playing) this.step();
        },
        step: function () {
          var self = this;
          if (!this.playing) return;
          var max = Math.max.apply(null, this.lanes.map(function (l) {
            return l.length;
          }).concat([1]));
          this.k = this.k >= max ? 1 : this.k + 1;
          this.paint();
          setTimeout(function () {
            self.step();
          }, reduced ? 0 : 60);
        },
        paint: function () {
          var lanes = this.el.querySelectorAll('.lane');
          for (var i = 0; i < lanes.length; i++) {
            var s = (this.lanes[i] || []).slice(0, this.k || (this.lanes[i] || []).length);
            var svg = lanes[i].querySelector('svg');
            var pts = s.map(function (v, j) {
              return ((j / Math.max(1, (this.lanes[i] || []).length - 1)) * 320).toFixed(1) + ',' + (115 - v * 110).toFixed(1);
            }, this).join(' ');
            svg.innerHTML = '<polyline points="' + pts + '" fill="none" stroke="currentColor" stroke-width="2"/>';
            var out = lanes[i].querySelector('.score-v');
            if (out) out.textContent = s.length ? s[s.length - 1].toFixed(2) : '0.00';
          }
        },
      };
    },

    // Docs search: a combobox over the prebuilt per language index.
    docSearch: function () {
      return {
        q: '',
        open: false,
        active: -1,
        results: [],
        status: '',
        index: null,
        src: '',
        rootUrl: '',
        init: function (el) {
          this.src = el.getAttribute('data-index');
          this.rootUrl = el.getAttribute('data-root') || '';
        },
        load: function () {
          var self = this;
          if (this.index) return;
          this.index = [];
          fetch(this.src)
            .then(function (r) {
              return r.json();
            })
            .then(function (d) {
              self.index = d;
              if (self.q) self.search();
            })
            .catch(function () {});
        },
        search: function () {
          var q = this.q.trim().toLowerCase();
          if (!this.index) this.load();
          if (!q) {
            this.results = [];
            this.open = false;
            this.status = '';
            return;
          }
          var words = q.split(/\s+/);
          var scored = [];
          (this.index || []).forEach(function (e) {
            var title = (e.t || '').toLowerCase();
            var text = (e.x || '').toLowerCase();
            var score = 0;
            for (var i = 0; i < words.length; i++) {
              var w = words[i];
              if (title.indexOf(w) >= 0) score += title.indexOf(w) === 0 ? 6 : 4;
              else if (text.indexOf(w) >= 0) score += 1;
              else return;
            }
            if (e.u.indexOf('#') < 0) score += 0.5;
            scored.push([score, e]);
          });
          scored.sort(function (a, b) {
            return b[0] - a[0];
          });
          this.results = scored.slice(0, 10).map(function (x) {
            return x[1];
          });
          this.active = this.results.length ? 0 : -1;
          this.open = true;
          this.status = String(this.results.length);
        },
        key: function (e) {
          var n = this.results.length;
          if (e.key === 'ArrowDown') {
            if (!this.open && this.q) this.open = true;
            if (n) this.active = (this.active + 1) % n;
          } else if (e.key === 'ArrowUp') {
            if (n) this.active = (this.active - 1 + n) % n;
          } else if (e.key === 'Enter') {
            if (this.active >= 0) this.go(this.active);
          } else if (e.key === 'Escape') {
            if (this.open) this.open = false;
            else this.q = '';
          } else return;
          e.preventDefault();
        },
        go: function (i) {
          var r = this.results[i];
          if (r) location.href = this.rootUrl + r.u;
        },
        close: function () {
          this.open = false;
        },
      };
    },
  };

  if (window.V && window.V.config) {
    Object.assign(window.V.config.globals, factories);
  }
  window.valkyrSite = factories;

  // ---------------------------------------------------------------- page behaviors

  function onReady(fn) {
    if (doc.readyState === 'loading') doc.addEventListener('DOMContentLoaded', fn);
    else fn();
  }

  onReady(function () {
    // Reveal on scroll.
    var revs = doc.querySelectorAll('.reveal');
    if ('IntersectionObserver' in window && !reduced) {
      var io = new IntersectionObserver(
        function (es) {
          es.forEach(function (en) {
            if (en.isIntersecting) {
              en.target.classList.add('in');
              io.unobserve(en.target);
            }
          });
        },
        { rootMargin: '0px 0px -8% 0px', threshold: 0.08 },
      );
      revs.forEach(function (r) {
        io.observe(r);
      });
    } else {
      revs.forEach(function (r) {
        r.classList.add('in');
      });
    }

    // Header gets a border once the page scrolls.
    var header = doc.querySelector('.site-header');
    var onScroll = function () {
      if (header) header.classList.toggle('scrolled', window.scrollY > 8);
    };
    window.addEventListener('scroll', onScroll, { passive: true });
    onScroll();

    // Count up the hero numbers once.
    if (!reduced && 'IntersectionObserver' in window) {
      var nums = doc.querySelectorAll('[data-count]');
      var co = new IntersectionObserver(function (es) {
        es.forEach(function (en) {
          if (!en.isIntersecting) return;
          co.unobserve(en.target);
          var el = en.target;
          var end = parseFloat(el.getAttribute('data-count'));
          if (!(end > 0)) return;
          var t0 = performance.now();
          var tick = function (now) {
            var k = Math.min(1, (now - t0) / 1200);
            var e = 1 - Math.pow(1 - k, 3);
            el.textContent = Math.round(end * e).toLocaleString('en-US');
            if (k < 1) requestAnimationFrame(tick);
          };
          requestAnimationFrame(tick);
        });
      });
      nums.forEach(function (n) {
        co.observe(n);
      });
    }

    // "/" focuses the docs search.
    var input = doc.getElementById('ds-input');
    if (input) {
      doc.addEventListener('keydown', function (e) {
        if (e.key === '/' && !/input|textarea|select/i.test((doc.activeElement || {}).tagName || '')) {
          e.preventDefault();
          input.focus();
        }
      });
    }

    // Highlight the current section in the docs table of contents.
    var tocLinks = doc.querySelectorAll('.toc a');
    if (tocLinks.length && 'IntersectionObserver' in window) {
      var map = {};
      tocLinks.forEach(function (a) {
        map[a.getAttribute('href').slice(1)] = a;
      });
      var heads = Array.prototype.filter.call(doc.querySelectorAll('.prose h2[id], .prose h3[id]'), function (h) {
        return map[h.id];
      });
      var to = new IntersectionObserver(
        function (es) {
          es.forEach(function (en) {
            if (en.isIntersecting) {
              tocLinks.forEach(function (a) {
                a.classList.remove('active');
              });
              map[en.target.id].classList.add('active');
            }
          });
        },
        { rootMargin: '0px 0px -70% 0px' },
      );
      heads.forEach(function (h) {
        to.observe(h);
      });
    }

    // Remember the language of the page the visitor chose to read.
    var lang = doc.body.getAttribute('data-lang');
    if (lang && store('valkyr-lang') && store('valkyr-lang') !== lang) store('valkyr-lang', lang);
  });
})();
