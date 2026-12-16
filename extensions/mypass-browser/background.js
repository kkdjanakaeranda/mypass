// MyPass Native Messaging Bridge (Manifest V3 Service Worker)
const HOST_NAME = "com.mypass.host";
const PENDING_SAVE_TTL_MS = 2 * 60 * 1000; // 2 minutes in-memory only

let nativePort = null;
const pendingQueue = [];
const pendingSavesByTab = new Map();
let lastAppliedAccent = null;

const ACCENT_GRADIENTS = {
  coral: ["#d9383a", "#ff7e6b"],
  ocean: ["#1d4ed8", "#60a5fa"],
  emerald: ["#059669", "#34d399"],
  violet: ["#6d28d9", "#a78bfa"],
};

function renderToolbarIconData(size, accent) {
  const [start, end] = ACCENT_GRADIENTS[accent] || ACCENT_GRADIENTS.coral;
  const canvas = new OffscreenCanvas(size, size);
  const ctx = canvas.getContext("2d");
  if (!ctx) return null;

  const s = size / 64;
  ctx.scale(s, s);

  // Rounded-square gradient background
  const grad = ctx.createLinearGradient(0, 0, 64, 64);
  grad.addColorStop(0, start);
  grad.addColorStop(1, end);
  ctx.fillStyle = grad;
  const r = 15;
  ctx.beginPath();
  ctx.moveTo(2 + r, 2);
  ctx.lineTo(62 - r, 2);
  ctx.quadraticCurveTo(62, 2, 62, 2 + r);
  ctx.lineTo(62, 62 - r);
  ctx.quadraticCurveTo(62, 62, 62 - r, 62);
  ctx.lineTo(2 + r, 62);
  ctx.quadraticCurveTo(2, 62, 2, 62 - r);
  ctx.lineTo(2, 2 + r);
  ctx.quadraticCurveTo(2, 2, 2 + r, 2);
  ctx.closePath();
  ctx.fill();

  // White shield
  ctx.fillStyle = "#ffffff";
  ctx.beginPath();
  ctx.moveTo(32, 12);
  ctx.lineTo(48, 18.5);
  ctx.lineTo(48, 31);
  ctx.bezierCurveTo(48, 41.8, 41.2, 49.4, 32, 53);
  ctx.bezierCurveTo(22.8, 49.4, 16, 41.8, 16, 31);
  ctx.lineTo(16, 18.5);
  ctx.closePath();
  ctx.fill();

  // Dark keyhole
  ctx.fillStyle = "#1e293b";
  ctx.beginPath();
  ctx.arc(32, 29.5, 4.8, 0, Math.PI * 2);
  ctx.fill();
  ctx.beginPath();
  ctx.moveTo(29.4, 33);
  ctx.lineTo(28.2, 42.5);
  ctx.lineTo(35.8, 42.5);
  ctx.lineTo(34.6, 33);
  ctx.closePath();
  ctx.fill();

  return ctx.getImageData(0, 0, size, size);
}

function syncToolbarIcon(theme) {
  if (!theme || !theme.accent || typeof OffscreenCanvas === "undefined") return;
  const accent = theme.accent.toLowerCase();
  if (accent === lastAppliedAccent) return;
  try {
    const img16 = renderToolbarIconData(16, accent);
    const img32 = renderToolbarIconData(32, accent);
    const img48 = renderToolbarIconData(48, accent);
    if (img16 && img32 && img48) {
      chrome.action.setIcon({ imageData: { 16: img16, 32: img32, 48: img48 } });
      lastAppliedAccent = accent;
    }
  } catch {
    // Keep default manifest icon if canvas rendering is unavailable
  }
}

function baseDomain(host) {
  const clean = (host || "").toLowerCase().replace(/^www\./, "");
  const parts = clean.split(".").filter(Boolean);
  if (parts.length <= 2) return clean;
  return parts.slice(-2).join(".");
}

function sameSiteHost(a, b) {
  if (!a || !b) return false;
  const ha = a.toLowerCase();
  const hb = b.toLowerCase();
  return ha === hb || baseDomain(ha) === baseDomain(hb);
}

chrome.tabs.onRemoved.addListener((tabId) => {
  pendingSavesByTab.delete(tabId);
});

function ensurePort() {
  if (nativePort) {
    return nativePort;
  }
  nativePort = chrome.runtime.connectNative(HOST_NAME);
  nativePort.onMessage.addListener((response) => {
    if (response && response.theme) {
      syncToolbarIcon(response.theme);
    }
    const resolver = pendingQueue.shift();
    if (resolver) {
      resolver.resolve(response);
    }
  });
  nativePort.onDisconnect.addListener(() => {
    const errMsg = chrome.runtime.lastError
      ? chrome.runtime.lastError.message
      : "Disconnected from MyPass native host.";
    nativePort = null;
    while (pendingQueue.length > 0) {
      const resolver = pendingQueue.shift();
      resolver.resolve({
        ok: false,
        unlocked: false,
        message: `MyPass bridge unavailable: ${errMsg}. Reconnect in MyPass Settings.`,
      });
    }
  });
  return nativePort;
}

function sendToHost(payload) {
  return new Promise((resolve) => {
    try {
      const port = ensurePort();
      pendingQueue.push({ resolve });
      port.postMessage(payload);
    } catch (err) {
      resolve({
        ok: false,
        unlocked: false,
        message: `Could not reach MyPass native host: ${err.message}`,
      });
    }
  });
}

chrome.runtime.onMessage.addListener((message, sender, sendResponse) => {
  if (!message) {
    return false;
  }

  const tabId = sender && sender.tab ? sender.tab.id : null;

  if (message.type === "MYPASS_STAGE_SAVE") {
    if (tabId != null && message.username && message.password) {
      pendingSavesByTab.set(tabId, {
        title: message.title || message.hostname || "",
        username: message.username,
        password: message.password,
        url: message.url || "",
        hostname: message.hostname || "",
        expiresAt: Date.now() + PENDING_SAVE_TTL_MS,
      });
    }
    sendResponse({ ok: true });
    return false;
  }

  if (message.type === "MYPASS_GET_PENDING_SAVE") {
    if (tabId == null) {
      sendResponse({ pending: null });
      return false;
    }
    const item = pendingSavesByTab.get(tabId);
    if (!item || Date.now() > item.expiresAt) {
      pendingSavesByTab.delete(tabId);
      sendResponse({ pending: null });
      return false;
    }
    if (message.hostname && !sameSiteHost(item.hostname, message.hostname)) {
      sendResponse({ pending: null });
      return false;
    }
    sendResponse({ pending: item });
    return false;
  }

  if (message.type === "MYPASS_CLEAR_PENDING_SAVE") {
    if (tabId != null) {
      pendingSavesByTab.delete(tabId);
    }
    sendResponse({ ok: true });
    return false;
  }

  if (!message.action) {
    return false;
  }
  sendToHost(message).then(sendResponse);
  return true; // keep message channel open for async response
});

// Sync toolbar icon color immediately when the extension service worker starts
sendToHost({ action: "status" }).catch(() => {});
