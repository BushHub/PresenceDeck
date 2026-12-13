// Download button: picks the installer for the visitor's OS from the latest
// GitHub release. Without JavaScript it simply opens the releases page.
// Demo: the app window and the tray panel switch profiles like the app does.
(function () {
  "use strict";

  var REPO = "BushHub/PresenceDeck";
  var API = "https://api.github.com/repos/" + REPO + "/releases/latest";
  var RELEASES = "https://github.com/" + REPO + "/releases";
  var CACHE_KEY = "pd-release";
  var CACHE_MS = 10 * 60 * 1000;
  var OS_LIST = ["windows", "macos", "linux"];

  var strings = JSON.parse(document.getElementById("strings").textContent);
  var $ = function (id) {
    return document.getElementById(id);
  };

  function format(text, values) {
    return text.replace(/\{(\w+)\}/g, function (_, key) {
      return values[key];
    });
  }

  // ---- Download ----

  function detectOs() {
    var ua = navigator.userAgent;
    var platform =
      (navigator.userAgentData && navigator.userAgentData.platform) || navigator.platform || "";
    if (
      /android|iphone|ipad|ipod/i.test(ua) ||
      (/mac/i.test(platform) && navigator.maxTouchPoints > 1)
    ) {
      return "mobile";
    }
    if (/win/i.test(platform) || /windows/i.test(ua)) return "windows";
    if (/mac/i.test(platform) || /mac os/i.test(ua)) return "macos";
    if (/linux|x11|cros/i.test(platform + " " + ua)) return "linux";
    return "unknown";
  }

  function detectArm() {
    var data = navigator.userAgentData;
    if (!data || !data.getHighEntropyValues) return Promise.resolve(null);
    return data
      .getHighEntropyValues(["architecture"])
      .then(function (v) {
        return v.architecture === "arm";
      })
      .catch(function () {
        return null;
      });
  }

  function find(assets, patterns) {
    for (var i = 0; i < patterns.length; i++) {
      for (var j = 0; j < assets.length; j++) {
        if (patterns[i].test(assets[j].name)) return assets[j];
      }
    }
    return null;
  }

  function pickAsset(assets, os, arm) {
    if (os === "windows") {
      var win = arm ? [/arm64.*setup\.exe$/i, /arm64.*\.msi$/i] : [];
      return find(assets, win.concat([/x64.*setup\.exe$/i, /setup\.exe$/i, /\.exe$/i, /\.msi$/i]));
    }
    if (os === "macos") {
      // Apple silicon is the default: Safari and Firefox do not report the CPU.
      var mac =
        arm === false ? [/x64\.dmg$/i, /x86_64\.dmg$/i] : [/aarch64\.dmg$/i, /arm64\.dmg$/i];
      return find(assets, [/universal\.dmg$/i].concat(mac, [/\.dmg$/i]));
    }
    if (os === "linux") return find(assets, [/\.AppImage$/i, /\.deb$/i, /\.rpm$/i]);
    return null;
  }

  function loadRelease() {
    try {
      var cached = JSON.parse(sessionStorage.getItem(CACHE_KEY) || "null");
      if (cached && Date.now() - cached.time < CACHE_MS) return Promise.resolve(cached.data);
    } catch (e) {
      // Storage can be disabled: just fetch again.
    }
    return fetch(API, { headers: { Accept: "application/vnd.github+json" } })
      .then(function (r) {
        if (!r.ok) throw new Error(String(r.status));
        return r.json();
      })
      .then(function (json) {
        var data = {
          tag: json.tag_name,
          // Only PresenceDeck builds count; anything else means 1.0 is not out yet.
          assets: (json.assets || [])
            .filter(function (a) {
              return /presencedeck/i.test(a.name);
            })
            .map(function (a) {
              return { name: a.name, url: a.browser_download_url };
            }),
        };
        try {
          sessionStorage.setItem(CACHE_KEY, JSON.stringify({ time: Date.now(), data: data }));
        } catch (e) {
          // Caching is optional.
        }
        return data;
      });
  }

  function link(href, text) {
    var a = document.createElement("a");
    a.href = href;
    a.textContent = text;
    return a;
  }

  function renderDownload(os, arm, release) {
    var button = $("dl");
    var label = $("dl-label");
    var meta = $("dl-meta");
    var other = $("dl-other");
    var assets = release ? release.assets : [];
    var known = OS_LIST.indexOf(os) !== -1;
    var asset = known ? pickAsset(assets, os, arm) : null;
    var version = release ? release.tag.replace(/^v\.?/i, "") : "";

    if (os === "mobile") {
      meta.textContent = strings.mobile;
    } else if (asset) {
      button.href = asset.url;
      label.textContent = format(strings.downloadFor, { os: strings.os[os] });
      meta.textContent = format(strings.version, { v: version });
    } else if (release && !assets.length) {
      meta.textContent = strings.prerelease;
    } else if (release && known) {
      meta.textContent = format(strings.soon, { os: strings.os[os] });
    }

    other.textContent = "";
    if (assets.length && os !== "mobile") {
      OS_LIST.forEach(function (name) {
        if (name === os) return;
        var a = pickAsset(assets, name, null);
        if (a) other.appendChild(link(a.url, strings.os[name]));
      });
      other.appendChild(link(RELEASES, strings.allReleases));
    }
  }

  var os = detectOs();
  detectArm().then(function (arm) {
    loadRelease()
      .then(function (release) {
        renderDownload(os, arm, release);
      })
      .catch(function () {
        renderDownload(os, arm, null);
      });
  });

  // Remember the language the visitor picked, so the Russian page stops redirecting.
  Array.prototype.slice.call(document.querySelectorAll("[data-lang]")).forEach(function (a) {
    a.addEventListener("click", function () {
      try {
        localStorage.setItem("pd-lang", a.getAttribute("data-lang"));
      } catch (e) {
        // Optional.
      }
    });
  });

  // ---- App window and tray demo: a copy of the interface mockup ----

  var profiles = strings.profiles;
  var current = 0;
  var on = true;
  var part = "details";
  var style = "k";
  var startedAt = Date.now() - (12 * 60 + 34) * 1000;
  var win = $("win");

  function clock(total) {
    var h = Math.floor(total / 3600);
    var m = Math.floor((total % 3600) / 60);
    var s = total % 60;
    var mm = (m < 10 ? "0" : "") + m + ":" + (s < 10 ? "0" : "") + s;
    return h ? h + ":" + mm : mm;
  }

  function set(id, text) {
    var el = $(id);
    if (el) el.textContent = text;
  }

  // Library pictures come in three sets: «Клавиши» (k), «Нашивки» (b), «Пиксели» (c).
  var base = document.documentElement.getAttribute("data-base") || "";

  function libSrc(name, set) {
    return base + "lib/" + (set === "k" ? "" : set + "-") + name + ".svg";
  }

  function img(id, name) {
    var el = $(id);
    if (!el) return;
    el.hidden = !name;
    // The tray panel in the mockup always shows «Клавиши».
    if (name) el.src = libSrc(name, el.hasAttribute("data-lib") ? style : "k");
  }

  function all(selector) {
    return Array.prototype.slice.call(document.querySelectorAll(selector));
  }

  function tick() {
    var t = clock(Math.floor((Date.now() - startedAt) / 1000));
    set("w-live", t);
    set("p-timer", t);
    set("k-timer", format(strings.passed, { t: t }));
    set("t-timer", format(strings.passed, { t: t }));
  }

  function renderInspector() {
    var p = profiles[current];
    var isImage = part === "image";
    $("i-image").hidden = !isImage;
    $("i-text").hidden = isImage;
    all(".dd-pick").forEach(function (el) {
      el.classList.toggle("on", el.getAttribute("data-part") === part);
    });
    if (isImage) {
      all("#i-grid button").forEach(function (el) {
        var topic = el.getAttribute("data-topic");
        el.setAttribute("aria-checked", String(topic === p.large));
        el.firstChild.src = libSrc(topic, style);
      });
      all(".dd-seg button").forEach(function (el) {
        el.setAttribute("aria-checked", String(el.getAttribute("data-ls") === style));
      });
      set("i-hover", p.hover);
      set("i-hover-left", String(128 - p.hover.length));
      return;
    }
    var info = strings.parts[part];
    var value = part === "buttons" ? p.button : p[part];
    set("i-title", info[0]);
    set("i-value", value);
    set("i-left", String(info[2] - value.length));
    set("i-help", info[1]);
    $("i-link-f").hidden = !info[3];
    var link = part === "details" || part === "buttons" ? strings.linkDetails : "";
    set("i-link", link || "https://");
    $("i-link").className = link ? "" : "dd-ph";
  }

  function select(index, keepTime) {
    var p = profiles[index];
    if (!keepTime) startedAt = Date.now();
    current = index;
    all(".dd-prof").forEach(function (b, i) {
      b.classList.toggle("on", i === index);
      b.setAttribute("aria-pressed", String(i === index));
    });
    all(".dd-row2[role=radio]").forEach(function (b, i) {
      b.classList.toggle("on", i === index);
      b.setAttribute("aria-checked", String(i === index));
    });
    set("w-title", p.title);
    set("w-type", p.type);
    ["name", "details", "state"].forEach(function (k) {
      set("w-" + k, p[k]);
      set("w-" + k + "-left", String(128 - p[k].length));
      set("p-" + k, p[k]);
      set("k-" + k, p[k]);
      set("t-" + k, p[k]);
    });
    set("p-verb", p.verb);
    set("k-verb", p.verb);
    set("t-verb", p.verb);
    img("w-large", p.large);
    img("p-large", p.large);
    img("k-large", p.large);
    img("t-img", p.large);
    img("w-small", p.small);
    img("p-small", p.small);
    img("k-small", p.small);
    set(
      "w-btn-help",
      p.button ? format(strings.buttonsSome, { b: p.button }) : strings.buttonsNone,
    );
    ["p-btn", "k-btn"].forEach(function (id) {
      set(id, p.button);
      $(id).hidden = !p.button;
    });
    if (!p.button && part === "buttons") part = "details";
    set("t-q", p.details);
    set("t-q-left", String(128 - p.details.length));
    set("t-status", on ? format(strings.onAir, { p: p.title }) : strings.offAir);
    set("t-off-help", format(strings.offHelp, { p: p.title }));
    renderInspector();
    tick();
  }

  function setTab(tab) {
    all(".dd-tab").forEach(function (b) {
      b.setAttribute("aria-selected", String(b.getAttribute("data-tab") === tab));
    });
    $("w-fields").hidden = tab !== "fields";
    $("w-card").hidden = tab !== "card";
  }

  function setOn(value) {
    on = value;
    if (on) startedAt = Date.now();
    $("t-switch").setAttribute("aria-checked", String(on));
    $("tray-demo").classList.toggle("off", !on);
    $("t-on").hidden = !on;
    $("t-off").hidden = on;
    select(current, true);
  }

  // The window is drawn at its real size (1200 x 760) and scaled to the page.
  function fit() {
    var shot = $("shot");
    if (shot && win) win.style.setProperty("--k", String(Math.min(1, shot.clientWidth / 1200)));
  }

  if (win) {
    all(".dd-prof").forEach(function (b, i) {
      b.addEventListener("click", function () {
        select(i);
      });
    });
    all(".dd-row2[role=radio]").forEach(function (b, i) {
      b.addEventListener("click", function () {
        select(i);
      });
    });
    all(".dd-tab").forEach(function (b) {
      b.addEventListener("click", function () {
        setTab(b.getAttribute("data-tab"));
      });
    });
    all(".dd-pick").forEach(function (b) {
      b.addEventListener("click", function () {
        part = b.getAttribute("data-part");
        renderInspector();
      });
    });
    all(".dd-seg button").forEach(function (b) {
      b.addEventListener("click", function () {
        style = b.getAttribute("data-ls");
        win.classList.toggle("ls-c", style === "c");
        select(current, true);
      });
    });
    all("#i-grid button").forEach(function (b) {
      b.addEventListener("click", function () {
        profiles[current].large = b.getAttribute("data-topic");
        all(".dd-row2[role=radio] img")[current].src = libSrc(profiles[current].large, "k");
        select(current, true);
      });
    });
    $("t-switch").addEventListener("click", function () {
      setOn(!on);
    });
    fit();
    window.addEventListener("resize", fit);
    var timerId = setInterval(tick, 1000);
    document.addEventListener("visibilitychange", function () {
      clearInterval(timerId);
      if (!document.hidden) {
        tick();
        timerId = setInterval(tick, 1000);
      }
    });
    select(0, true);
  }
})();
