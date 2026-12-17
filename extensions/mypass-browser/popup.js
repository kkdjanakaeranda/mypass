const contentEl = document.getElementById("content");
const statusEl = document.getElementById("status");
const vaultLabelEl = document.getElementById("vault-label");
const lockBtn = document.getElementById("lock-btn");

function setStatus(msg) {
  if (!msg) {
    statusEl.classList.add("hidden");
    statusEl.textContent = "";
  } else {
    statusEl.classList.remove("hidden");
    statusEl.textContent = msg;
  }
}

function applyTheme(theme) {
  if (!theme) return;
  document.documentElement.setAttribute("data-mypass-accent", theme.accent || "coral");
  document.documentElement.setAttribute("data-mypass-dark", theme.dark_mode ? "true" : "false");
}

function sendHost(payload) {
  return new Promise((resolve) => {
    chrome.runtime.sendMessage(payload, (resp) => {
      if (chrome.runtime.lastError) {
        resolve({ ok: false, unlocked: false, message: chrome.runtime.lastError.message });
      } else {
        if (resp && resp.theme) {
          applyTheme(resp.theme);
        }
        resolve(resp || { ok: false, unlocked: false, message: "No response." });
      }
    });
  });
}

async function getActiveTab() {
  const tabs = await chrome.tabs.query({ active: true, currentWindow: true });
  return tabs[0] || null;
}

function renderLocked(passkeyAvailable) {
  lockBtn.classList.add("hidden");
  const passkeyBtnHtml = passkeyAvailable
    ? `<button id="passkey-unlock-btn" class="secondary-btn" type="button" style="margin-top:8px;">Unlock with Windows Hello / Passkey</button>`
    : "";
  contentEl.innerHTML = `
    <form id="unlock-form" class="card">
      <div class="label">MASTER PASSWORD</div>
      <input id="master-pw" class="input" type="password" placeholder="Enter master password..." autofocus />
      <button class="primary-btn" type="submit">Unlock Vault</button>
      ${passkeyBtnHtml}
    </form>
  `;
  const form = document.getElementById("unlock-form");
  const pw = document.getElementById("master-pw");
  form.addEventListener("submit", async (e) => {
    e.preventDefault();
    setStatus("");
    const res = await sendHost({ action: "unlock", master_password: pw.value });
    if (res.ok && res.unlocked) {
      await refresh();
    } else {
      setStatus(res.message || "Could not unlock vault.");
    }
  });
  const pkBtn = document.getElementById("passkey-unlock-btn");
  if (pkBtn) {
    pkBtn.addEventListener("click", async () => {
      setStatus("");
      pkBtn.disabled = true;
      pkBtn.textContent = "Verifying Windows Hello...";
      const res = await sendHost({ action: "unlock_passkey" });
      if (res.ok && res.unlocked) {
        await refresh();
      } else {
        setStatus(res.message || "Windows Hello verification failed.");
        pkBtn.disabled = false;
        pkBtn.textContent = "Unlock with Windows Hello / Passkey";
      }
    });
  }
}

function renderUnlocked(tab, domain, entries) {
  lockBtn.classList.remove("hidden");
  contentEl.innerHTML = "";

  const header = document.createElement("div");
  header.className = "label";
  header.textContent = domain ? `MATCHING LOGINS FOR ${domain.toUpperCase()}` : "VAULT ITEMS";
  contentEl.appendChild(header);

  if (!entries.length) {
    const empty = document.createElement("div");
    empty.className = "card";
    empty.style.fontSize = "12px";
    empty.style.color = "#64748b";
    empty.textContent = domain
      ? `No credentials saved for ${domain} yet.`
      : "Open a website to autofill credentials.";
    contentEl.appendChild(empty);
    return;
  }

  for (const entry of entries) {
    const row = document.createElement("div");
    row.className = "entry-row";

    const avatar = document.createElement("div");
    avatar.className = "avatar";
    avatar.textContent = (entry.title || "?").charAt(0).toUpperCase();

    const info = document.createElement("div");
    info.className = "entry-info";
    info.innerHTML = `<div class="entry-title"></div><div class="entry-user"></div>`;
    info.querySelector(".entry-title").textContent = entry.title;
    info.querySelector(".entry-user").textContent = entry.username || domain;

    const pill = document.createElement("span");
    pill.className = "fill-pill";
    pill.textContent = "Fill";

    row.append(avatar, info, pill);
    row.addEventListener("click", async () => {
      const res = await sendHost({ action: "get_secret", id: entry.id, domain });
      if (res.ok && res.secret && tab && tab.id) {
        chrome.tabs.sendMessage(tab.id, { type: "MYPASS_FILL_TAB", secret: res.secret }, () => {
          window.close();
        });
      } else {
        setStatus(res.message || "Could not retrieve credential.");
      }
    });
    contentEl.appendChild(row);
  }
}

async function refresh() {
  setStatus("");
  const tab = await getActiveTab();
  let domain = "";
  if (tab && tab.url) {
    try {
      domain = new URL(tab.url).hostname;
    } catch {
      domain = "";
    }
  }

  const st = await sendHost({ action: "status" });
  if (st.vault_name) {
    vaultLabelEl.textContent = st.vault_name;
  }
  if (!st.ok) {
    setStatus(st.message);
    renderLocked(Boolean(st.passkey_available));
    return;
  }
  if (!st.unlocked) {
    renderLocked(Boolean(st.passkey_available));
    return;
  }

  const q = await sendHost({ action: "query", domain });
  if (!q.ok) {
    setStatus(q.message);
    renderLocked(Boolean(q.passkey_available ?? st.passkey_available));
    return;
  }
  renderUnlocked(tab, domain, q.entries || []);
}

lockBtn.addEventListener("click", async () => {
  await sendHost({ action: "lock" });
  await refresh();
});

refresh();
