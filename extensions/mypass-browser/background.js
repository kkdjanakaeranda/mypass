// MyPass Native Messaging Bridge (Manifest V3 Service Worker)
const HOST_NAME = "com.mypass.host";

let nativePort = null;
const pendingQueue = [];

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
        message: `MyPass bridge unavailable: ${errMsg}. Run install-host.ps1 first.`,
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

chrome.runtime.onMessage.addListener((message, _sender, sendResponse) => {
  if (!message || !message.action) {
    return false;
  }
  sendToHost(message).then(sendResponse);
  return true; // keep message channel open for async response
});
