// MyPass Native Messaging Bridge (Manifest V3 Service Worker)
const HOST_NAME = "com.mypass.host";
const PENDING_SAVE_TTL_MS = 2 * 60 * 1000; // 2 minutes in-memory only

let nativePort = null;
const pendingQueue = [];
const pendingSavesByTab = new Map();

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
