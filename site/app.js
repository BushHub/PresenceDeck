// Picks the right installer from the latest GitHub release for the visitor's OS.
// Without JavaScript the button simply opens the releases page.
(function () {
  "use strict";

  var REPO = "BushHub/PresenceDeck";
  var API = "https://api.github.com/repos/" + REPO + "/releases/latest";
  var RELEASES = "https://github.com/" + REPO + "/releases";
  var CACHE_KEY = "pd-release";
  var CACHE_MS = 10 * 60 * 1000;
  var OS_LIST = ["windows", "macos", "linux"];

  var strings = JSON.parse(document.getElementById("strings").textContent);
  var button = document.getElementById("dl");
  var label = document.getElementById("dl-label");
  var meta = document.getElementById("dl-meta");
  var other = document.getElementById("dl-other");
  var notice = document.getElementById("dl-notice");

  function format(text, values) {
    return text.replace(/\{(\w+)\}/g, function (_, key) {
      return values[key];
    });
  }

  function detectOs() {
    var ua = navigator.userAgent;
    var platform = (navigator.userAgentData && navigator.userAgentData.platform) || navigator.platform || "";
    if (/android|iphone|ipad|ipod/i.test(ua) || (/mac/i.test(platform) && navigator.maxTouchPoints > 1)) {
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
      return find(assets, win.concat([/x64.*setup\.exe$/i, /setup\.exe$/i, /\.exe$/i, /x64.*\.msi$/i, /\.msi$/i]));
    }
    if (os === "macos") {
      // Apple silicon is the default: Safari and Firefox do not report the CPU.
      var mac = arm === false ? [/x64\.dmg$/i, /x86_64\.dmg$/i] : [/aarch64\.dmg$/i, /arm64\.dmg$/i];
      return find(assets, [/universal\.dmg$/i].concat(mac, [/\.dmg$/i]));
    }
    if (os === "linux") {
      return find(assets, [/\.AppImage$/i, /\.deb$/i, /\.rpm$/i]);
    }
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
          assets: (json.assets || []).map(function (a) {
            return { name: a.name, url: a.browser_download_url };
          }),
        };
        try {
          sessionStorage.setItem(CACHE_KEY, JSON.stringify({ time: Date.now(), data: data }));
        } catch (e) {
          // Ignore: caching is optional.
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

  function render(os, arm, release) {
    var assets = release ? release.assets : [];
    // Releases before 1.0 are the old BushPresence 3.x builds.
    var legacy = release && !assets.some(function (a) {
      return /presencedeck/i.test(a.name);
    });
    var version = release ? release.tag.replace(/^v\.?/i, "") : "";
    var known = OS_LIST.indexOf(os) !== -1;
    var asset = known && release ? pickAsset(assets, os, arm) : null;

    if (os === "mobile") {
      label.textContent = strings.download;
      meta.textContent = strings.mobile;
    } else if (asset) {
      button.href = asset.url;
      label.textContent = format(strings.downloadFor, { os: strings.os[os] });
      meta.textContent = format(legacy ? strings.legacyVersion : strings.version, { v: version });
    } else if (known) {
      label.textContent = strings.download;
      meta.textContent = release ? format(strings.soon, { os: strings.os[os] }) : strings.platforms;
    } else {
      meta.textContent = strings.platforms;
    }

    notice.hidden = !legacy;

    other.textContent = "";
    if (release && !legacy && os !== "mobile") {
      OS_LIST.forEach(function (name) {
        if (name === os) return;
        var a = pickAsset(assets, name, null);
        if (a) other.appendChild(link(a.url, strings.os[name]));
      });
    }
    other.appendChild(link(RELEASES, strings.allReleases));
  }

  var os = detectOs();
  detectArm().then(function (arm) {
    loadRelease()
      .then(function (release) {
        render(os, arm, release);
      })
      .catch(function () {
        render(os, arm, null);
      });
  });

  // Remember an explicit language choice so the auto-redirect stops.
  Array.prototype.forEach.call(document.querySelectorAll("[data-lang]"), function (a) {
    a.addEventListener("click", function () {
      try {
        localStorage.setItem("pd-lang", a.getAttribute("data-lang"));
      } catch (e) {
        // Ignore: the choice just will not be remembered.
      }
    });
  });
})();
