mergeInto(LibraryManager.library, {
  mv_js_init_bridge__deps: [
    "malloc",
    "free",
    "$UTF8ToString",
    "$stringToUTF8",
    "$lengthBytesUTF8",
  ],
  mv_js_init_bridge: function () {
    if (globalThis.__mvBridgeInitialized) {
      return;
    }
    globalThis.__mvBridgeInitialized = true;

    function pushHash() {
      if (typeof _mv_on_hash_change !== "function") {
        return;
      }
      var hash = window.location.hash || "#";
      var len = lengthBytesUTF8(hash) + 1;
      var ptr = _malloc(len);
      if (ptr) {
        try {
          stringToUTF8(hash, ptr, len);
          _mv_on_hash_change(ptr);
        } finally {
          _free(ptr);
        }
      }
    }

    function pushColorScheme(mq) {
      if (typeof _mv_on_color_scheme === "function") {
        _mv_on_color_scheme(mq.matches ? 1 : 0);
      }
    }

    function pushReducedMotion(mq) {
      if (typeof _mv_on_reduced_motion === "function") {
        _mv_on_reduced_motion(mq.matches ? 1 : 0);
      }
    }

    window.addEventListener("hashchange", pushHash);
    pushHash();

    if (window.matchMedia) {
      var darkMq = window.matchMedia("(prefers-color-scheme: dark)");
      pushColorScheme(darkMq);
      if (darkMq.addEventListener) {
        darkMq.addEventListener("change", pushColorScheme);
      }

      var motionMq = window.matchMedia("(prefers-reduced-motion: reduce)");
      pushReducedMotion(motionMq);
      if (motionMq.addEventListener) {
        motionMq.addEventListener("change", pushReducedMotion);
      }
    }

    try {
      var canvas = Module && Module.canvas ? Module.canvas : document.getElementById("canvas");
      if (canvas) {
        var gl = canvas.getContext("webgl2");
        if (gl && "drawingBufferColorSpace" in gl) {
          gl.drawingBufferColorSpace = "srgb";
        }
      }
    } catch (_err) {
      // Fallback silently to default sRGB drawing buffer.
    }
  },

  mv_js_set_hash: function (ptr) {
    if (!ptr) {
      return;
    }
    var next = UTF8ToString(ptr);
    if (window.location.hash !== next) {
      window.history.replaceState(null, "", next);
    }
  },

  mv_js_open_url: function (ptr) {
    if (!ptr) {
      return;
    }
    var url = UTF8ToString(ptr);
    if (url.indexOf("https://") === 0 || url.indexOf("http://") === 0) {
      window.open(url, "_blank", "noopener,noreferrer");
    }
  },
});
