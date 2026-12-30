/* Framework-free kit layer: docs/static-layer.md. ES2019, no dependencies, no network, no eval. */
(function (w, d) {
  if (!w.customElements) return;
  /* BEGIN themeCore: generated from src/theme/themeCore.js by `just release-static-build`; do not edit here */
  var THEME_KEY = "ui.theme.v1";

  /** `light`, `dark` or `system`; anything else is `undefined`. */
  function parsePreference(raw) {
    return raw === "light" || raw === "dark" || raw === "system" ? raw : undefined;
  }

  /** `system` follows the OS; the other two are themselves. */
  function resolveTheme(preference, prefersDark) {
    if (preference === "system") return prefersDark ? "dark" : "light";
    return preference;
  }

  /** The remembered preference, or `undefined` when nothing valid is stored or storage is blocked. */
  function readPreference(storage, key) {
    try {
      return parsePreference(storage.getItem(key));
    } catch (e) {
      return undefined;
    }
  }

  /** Sets `data-theme` (light|dark) and `color-scheme` on `root`; returns what was applied. */
  function applyThemeTo(root, preference, prefersDark) {
    var resolved = resolveTheme(preference, prefersDark);
    root.setAttribute("data-theme", resolved);
    root.style.colorScheme = resolved;
    return resolved;
  }
  /* END themeCore */
  var KEY = THEME_KEY;
  var root = d.documentElement;
  var dark = function () {
    try {
      return w.matchMedia("(prefers-color-scheme: dark)").matches;
    } catch (e) {
      return false;
    }
  };
  var store = function () {
    try {
      return w.localStorage;
    } catch (e) {
      return undefined;
    }
  };
  var read = function () {
    return readPreference(store(), KEY) || "system";
  };
  function apply(pref) {
    applyThemeTo(root, pref, dark());
  }

  /* <ui-theme-switch> wraps radio inputs (name, value light|dark|system); without script they are plain radios. */
  customElements.define(
    "ui-theme-switch",
    class extends HTMLElement {
      connectedCallback() {
        var self = this;
        var pref = read();
        var radios = [].slice.call(self.querySelectorAll('input[type="radio"]'));
        radios.forEach(function (r) {
          r.checked = r.value === pref;
        });
        apply(pref);
        self.addEventListener("change", function (e) {
          var v = e.target && e.target.value;
          if (v !== "light" && v !== "dark" && v !== "system") return;
          try {
            if (v === "system") w.localStorage.removeItem(KEY);
            else w.localStorage.setItem(KEY, v);
          } catch (x) {
            /* private mode: the choice lasts for this page only */
          }
          apply(v);
        });
        try {
          w.matchMedia("(prefers-color-scheme: dark)").addEventListener("change", function () {
            if (read() === "system") apply("system");
          });
        } catch (x) {
          /* no matchMedia: system stays light */
        }
      }
    },
  );

  /* <ui-about> wraps a <button data-open> and a <dialog>; without script the dialog's content shows inline (ui.css). */
  customElements.define(
    "ui-about",
    class extends HTMLElement {
      connectedCallback() {
        var self = this;
        var dlg = self.querySelector("dialog");
        if (!dlg) return;
        self.addEventListener("click", function (e) {
          var t = e.target;
          if (t && t.closest && t.closest("button[data-open]")) {
            if (dlg.showModal) dlg.showModal();
            else dlg.setAttribute("open", "");
          } else if (t === dlg && dlg.close) {
            dlg.close(); /* a click on the backdrop lands on the dialog element itself */
          }
        });
      }
    },
  );

  /* <ui-copy data-text="..."> or <ui-copy data-target="#id"> around a <button>; sets data-state="copied" for 2 s. */
  customElements.define(
    "ui-copy",
    class extends HTMLElement {
      connectedCallback() {
        var self = this;
        self.addEventListener("click", function (e) {
          var b = e.target && e.target.closest && e.target.closest("button");
          if (!b || !self.contains(b)) return;
          var el = self.dataset.target ? d.querySelector(self.dataset.target) : null;
          var text = el ? el.textContent : self.dataset.text || "";
          var done = function (ok) {
            self.dataset.state = ok ? "copied" : "failed";
            w.setTimeout(function () {
              delete self.dataset.state;
            }, 2000);
          };
          try {
            w.navigator.clipboard.writeText(text).then(
              function () {
                done(true);
              },
              function () {
                done(false);
              },
            );
          } catch (x) {
            done(false);
          }
        });
      }
    },
  );
})(window, document);

/* Language picker (same code as language-picker.js): docs/static-language-picker.md. */
(function (d) {
  var root = d.documentElement;
  if (root.hasAttribute("data-ui-lang-ready")) return;
  root.setAttribute("data-ui-lang-ready", "");
  var KEY = "ui-lang";
  var pickers = [].slice.call(d.querySelectorAll("[data-ui-lang]"));
  var code = function (el) {
    return el.getAttribute("data-lang") || el.getAttribute("lang") || el.value || "";
  };
  var items = function (p) {
    return [].slice.call(p.querySelectorAll("option,a,button"));
  };
  var find = function (c) {
    for (var i = 0; i < pickers.length; i++)
      for (var list = items(pickers[i]), j = 0; j < list.length; j++) if (code(list[j]) === c) return list[j];
  };
  var isLink = (el) => el.tagName === "A" && (el.getAttribute("href") || "#")[0] !== "#";
  function show(c) {
    pickers.forEach(function (p) {
      if (p.tagName === "SELECT") p.value = c;
      items(p).forEach(function (el) {
        if (code(el) === c) el.setAttribute("aria-current", "true");
        else el.removeAttribute("aria-current");
      });
    });
  }
  function pick(c, save) {
    var el = find(c);
    if (!el) return;
    root.lang = c;
    root.dir = el.getAttribute("dir") === "rtl" ? "rtl" : "ltr";
    show(c);
    if (save)
      try {
        localStorage.setItem(KEY, c);
      } catch (e) {
        /* private mode: the choice lasts for this page only */
      }
    d.dispatchEvent(new CustomEvent("ui-language", { detail: { lang: c } }));
  }
  var saved;
  try {
    saved = localStorage.getItem(KEY);
  } catch (e) {
    saved = null;
  }
  var was = saved && find(saved);
  if (was && !isLink(was)) pick(saved, false);
  else show(root.lang);
  pickers.forEach(function (p) {
    p.addEventListener(p.tagName === "SELECT" ? "change" : "click", function (e) {
      var t = p.tagName === "SELECT" ? p.selectedOptions[0] : e.target.closest("a,button");
      if (!t || !p.contains(t)) return;
      if (!isLink(t)) e.preventDefault();
      pick(code(t), true);
    });
  });
})(document);
