mergeInto(LibraryManager.library, {
  $FenestraWebHost: {
    canvas: null,
    logicalWidth: 0,
    logicalHeight: 0,
    presentation: 0,
    running: false,
    audioCtx: null,
    audioNode: null,
    audioPtr: 0,
    audioFrames: 0,

    module() {
      return typeof Module === "object" ? Module : globalThis.Module;
    },

    surfaceRect() {
      const rect = this.canvas.getBoundingClientRect();
      if (
        !Number.isFinite(rect.left)
        || !Number.isFinite(rect.top)
        || !Number.isFinite(rect.width)
        || !Number.isFinite(rect.height)
        || rect.width <= 0
        || rect.height <= 0
      ) {
        throw new Error("aesopfenestra canvas has invalid browser geometry");
      }
      return rect;
    },

    point(event, rect) {
      if (!Number.isFinite(event.clientX) || !Number.isFinite(event.clientY)) {
        throw new Error("aesopfenestra pointer coordinates are invalid");
      }
      return {
        x: (event.clientX - rect.left) * this.logicalWidth / rect.width,
        y: (event.clientY - rect.top) * this.logicalHeight / rect.height,
      };
    },

    wheelDelta(event, rect) {
      if (!Number.isFinite(event.deltaY)) {
        throw new Error("aesopfenestra wheel delta is invalid");
      }

      if (event.deltaMode !== 0) {
        throw new Error(
          `aesopfenestra wheel input requires pixel-mode deltas, got mode ${event.deltaMode}`,
        );
      }

      return event.deltaY * this.logicalHeight / rect.height;
    },

    setStatus(message, failed) {
      const status = document.getElementById("runtime-status");
      const detail = document.getElementById("runtime-detail");
      if (status) {
        status.textContent = failed ? "Stopped" : message;
        status.dataset.state = failed ? "error" : "ready";
      }
      if (detail && failed) {
        detail.textContent = message;
      }
      document.dispatchEvent(new CustomEvent("aesopfenestra-status", {
        detail: { message, failed },
      }));
    },

    resumeAudio() {
      if (this.audioCtx && this.audioCtx.state === "suspended") {
        this.audioCtx.resume().catch(() => {});
      }
    },

    stopAudio() {
      if (this.audioNode) {
        try {
          this.audioNode.disconnect();
        } catch (_) {}
        this.audioNode.onaudioprocess = null;
        this.audioNode = null;
      }
      if (this.audioCtx) {
        this.audioCtx.close().catch(() => {});
        this.audioCtx = null;
      }
      if (this.audioPtr) {
        try {
          this.module()._free(this.audioPtr);
        } catch (_) {}
        this.audioPtr = 0;
        this.audioFrames = 0;
      }
    },

    stop(message) {
      const wasRunning = this.running;
      this.running = false;
      this.presentation += 1;
      this.stopAudio();
      document.body.dataset.runtime = "stopped";
      if (wasRunning) {
        _emscripten_cancel_main_loop();
        this.module()._aesopfenestra_web_pointer_cancel();
      }
      this.setStatus(message, true);
    },
  },

  aesopfenestra_web_install__deps: ["$FenestraWebHost"],
  aesopfenestra_web_install(width, height) {
    const host = FenestraWebHost;
    const canvas = document.getElementById("aesopfenestra-canvas");
    const screen = document.getElementById("phone-screen");
    if (!canvas) {
      throw new Error("aesopfenestra canvas was not found");
    }
    if (!screen) {
      throw new Error("aesopfenestra phone screen was not found");
    }
    const exactMatch =
      screen.dataset.displayWidth === String(width)
      && screen.dataset.displayHeight === String(height);
    const rotatedMatch =
      screen.dataset.displayWidth === String(height)
      && screen.dataset.displayHeight === String(width);
    if (!exactMatch && !rotatedMatch) {
      throw new Error("aesopfenestra browser and runtime display sizes do not match");
    }
    const orientation = width > height ? "landscape" : "portrait";
    screen.dataset.displayWidth = String(width);
    screen.dataset.displayHeight = String(height);
    screen.dataset.orientation = orientation;
    const shell = typeof screen.closest === "function"
      ? screen.closest(".phone-shell")
      : null;
    if (shell) {
      shell.dataset.orientation = orientation;
    }
    document.dispatchEvent(new CustomEvent("aesopfenestra-orientation", {
      detail: { width, height, orientation },
    }));
    host.canvas = canvas;
    host.logicalWidth = width;
    host.logicalHeight = height;
    host.running = true;
    screen.style.aspectRatio = `${width} / ${height}`;
    canvas.dataset.logicalWidth = String(width);
    canvas.dataset.logicalHeight = String(height);
    canvas.hidden = false;
    canvas.tabIndex = 0;
    canvas.setAttribute("aria-label", "Running Android application");

    canvas.addEventListener("pointerdown", (event) => {
      host.resumeAudio();
      const rect = host.surfaceRect();
      const point = host.point(event, rect);
      canvas.setPointerCapture(event.pointerId);
      canvas.focus();
      host.module()._aesopfenestra_web_pointer_down(point.x, point.y, performance.now());
      event.preventDefault();
    });
    canvas.addEventListener("pointermove", (event) => {
      const rect = host.surfaceRect();
      const point = host.point(event, rect);
      host.module()._aesopfenestra_web_pointer_move(point.x, point.y);
    });
    canvas.addEventListener("pointerup", (event) => {
      const rect = host.surfaceRect();
      const point = host.point(event, rect);
      host.module()._aesopfenestra_web_pointer_up(point.x, point.y, performance.now());
      event.preventDefault();
    });
    canvas.addEventListener("pointercancel", () => {
      host.module()._aesopfenestra_web_pointer_cancel();
    });
    canvas.addEventListener("wheel", (event) => {
      try {
        const rect = host.surfaceRect();
        const point = host.point(event, rect);
        const deltaY = host.wheelDelta(event, rect);
        host.module()._aesopfenestra_web_wheel(deltaY, point.x, point.y);
      } catch (error) {
        host.stop(String(error));
      }
      event.preventDefault();
    }, { passive: false });
    canvas.addEventListener("keydown", (event) => {
      host.resumeAudio();
      const keys = {
        Enter: 1,
        Backspace: 2,
        Delete: 3,
        ArrowLeft: 4,
        ArrowRight: 5,
        Home: 6,
        End: 7,
      };
      const key = keys[event.key] || 0;
      const characters = Array.from(event.key);
      const codePoint = key === 0 && characters.length === 1
        ? characters[0].codePointAt(0)
        : 0;
      if (key === 0 && codePoint === 0) {
        return;
      }
      host.module()._aesopfenestra_web_key(key, codePoint);
      event.preventDefault();
    });

    document.body.dataset.runtime = "running";
  },

  aesopfenestra_web_present_png__deps: ["$FenestraWebHost"],
  aesopfenestra_web_present_png(data, length, pixelWidth, pixelHeight) {
    const host = FenestraWebHost;
    const bytes = HEAPU8.slice(data, data + length);
    const generation = ++host.presentation;
    createImageBitmap(new Blob([bytes], { type: "image/png" })).then((bitmap) => {
      if (generation !== host.presentation || !host.canvas) {
        bitmap.close();
        return;
      }
      const context = host.canvas.getContext("2d", { alpha: false });
      host.canvas.width = pixelWidth;
      host.canvas.height = pixelHeight;
      context.imageSmoothingEnabled = true;
      context.clearRect(0, 0, pixelWidth, pixelHeight);
      context.drawImage(bitmap, 0, 0, pixelWidth, pixelHeight);
      bitmap.close();
      host.canvas.dataset.presented = String(generation);
      host.canvas.dataset.pixelWidth = String(pixelWidth);
      host.canvas.dataset.pixelHeight = String(pixelHeight);
      document.dispatchEvent(new CustomEvent("aesopfenestra-frame", {
        detail: {
          generation,
          logicalWidth: host.logicalWidth,
          logicalHeight: host.logicalHeight,
          pixelWidth,
          pixelHeight,
        },
      }));
    }).catch((error) => host.stop(String(error)));
  },

  aesopfenestra_web_device_pixel_ratio() {
    return globalThis.devicePixelRatio || 1;
  },

  aesopfenestra_web_status__deps: ["$FenestraWebHost"],
  aesopfenestra_web_status(data, length) {
    FenestraWebHost.setStatus(UTF8ToString(data, length), false);
  },

  aesopfenestra_web_error__deps: ["$FenestraWebHost"],
  aesopfenestra_web_error(data, length) {
    FenestraWebHost.stop(UTF8ToString(data, length));
  },

  aesopfenestra_web_ui_dump__deps: ["$FenestraWebHost"],
  aesopfenestra_web_ui_dump(data, length) {
    const dump = UTF8ToString(data, length);
    FenestraWebHost.module().aesopfenestraUiDump = dump;
    document.dispatchEvent(new CustomEvent("aesopfenestra-ui-dump", {
      detail: { dump },
    }));
  },

  aesopfenestra_web_audio_start__deps: ["$FenestraWebHost"],
  aesopfenestra_web_audio_start() {
    const host = FenestraWebHost;
    if (host.audioCtx) {
      host.resumeAudio();
      return;
    }
    const AudioCtx = globalThis.AudioContext || globalThis.webkitAudioContext;
    if (!AudioCtx) {
      return;
    }
    let ctx;
    try {
      ctx = new AudioCtx();
    } catch (_) {
      return;
    }
    const frames = 2048;
    const mod = host.module();
    const ptr = mod._malloc(frames * 2 * 4);
    if (!ptr) {
      ctx.close().catch(() => {});
      return;
    }
    mod._aesopfenestra_web_audio_set_sample_rate(Math.round(ctx.sampleRate || 48000));
    const node = ctx.createScriptProcessor(frames, 0, 2);
    node.onaudioprocess = (event) => {
      const outL = event.outputBuffer.getChannelData(0);
      const outR = event.outputBuffer.getChannelData(1);
      if (!host.running || !host.audioPtr) {
        outL.fill(0);
        outR.fill(0);
        return;
      }
      const n = Math.min(outL.length, host.audioFrames);
      mod._aesopfenestra_web_audio_mix(host.audioPtr, n);
      const base = host.audioPtr >> 2;
      for (let i = 0; i < n; i++) {
        outL[i] = HEAPF32[base + i * 2];
        outR[i] = HEAPF32[base + i * 2 + 1];
      }
    };
    node.connect(ctx.destination);
    host.audioCtx = ctx;
    host.audioNode = node;
    host.audioPtr = ptr;
    host.audioFrames = frames;
    host.resumeAudio();
  },

  aesopfenestra_web_open_url(data, length) {
    const url = UTF8ToString(data, length);
    const opened = window.open("", "_blank");
    if (!opened) {
      return 0;
    }
    opened.opener = null;
    opened.location.replace(url);
    return 1;
  },
});
