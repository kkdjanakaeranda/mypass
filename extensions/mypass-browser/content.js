// MyPass Inline Credential Detector & Autofill Popup (Google Password Manager style)
(() => {
  let activePopup = null;
  let activeInput = null;
  let saveToast = null;

  function isVisible(el) {
    if (!el || el.disabled || el.readOnly) return false;
    const rect = el.getBoundingClientRect();
    return rect.width > 0 && rect.height > 0;
  }

  function isPasswordField(el) {
    return el && el.tagName === "INPUT" && el.type === "password";
  }

  function isUsernameOrEmailField(el) {
    if (!el || el.tagName !== "INPUT") return false;
    const type = (el.type || "text").toLowerCase();
    if (!["text", "email", "tel"].includes(type)) return false;
    if (type === "email") return true;

    const ac = (el.autocomplete || "").toLowerCase();
    if (ac.includes("username") || ac.includes("email")) return true;

    const hint = `${el.name || ""} ${el.id || ""} ${el.placeholder || ""}`.toLowerCase();
    return /(user|email|login|account|identifier|handle)/.test(hint);
  }

  function isCredentialField(el) {
    return isVisible(el) && (isPasswordField(el) || isUsernameOrEmailField(el));
  }

  function findFormPair(focused) {
    const scope = focused.form || focused.closest("form") || document;
    const inputs = Array.from(scope.querySelectorAll("input")).filter(isVisible);

    let passField = isPasswordField(focused)
      ? focused
      : inputs.find((i) => isPasswordField(i)) || null;

    let userField = isUsernameOrEmailField(focused) ? focused : null;
    if (!userField && passField) {
      const idx = inputs.indexOf(passField);
      for (let i = idx - 1; i >= 0; i--) {
        if (isUsernameOrEmailField(inputs[i]) || inputs[i].type === "text") {
          userField = inputs[i];
          break;
        }
      }
    }
    return { userField, passField };
  }

  function setNativeValue(input, value) {
    if (!input || value == null) return;
    const proto = Object.getPrototypeOf(input);
    const setter = Object.getOwnPropertyDescriptor(proto, "value")?.set;
    if (setter) {
      setter.call(input, value);
    } else {
      input.value = value;
    }
    input.dispatchEvent(new Event("input", { bubbles: true }));
    input.dispatchEvent(new Event("change", { bubbles: true }));
  }

  function removePopup() {
    if (activePopup) {
      activePopup.remove();
      activePopup = null;
    }
  }

  function positionPopup(popup, target) {
    const rect = target.getBoundingClientRect();
    const top = Math.min(rect.bottom + 6, window.innerHeight - 260);
    const left = Math.max(8, Math.min(rect.left, window.innerWidth - 316));
    popup.style.top = `${Math.max(8, top)}px`;
    popup.style.left = `${left}px`;
  }

  function sendMessage(payload) {
    return new Promise((resolve) => {
      try {
        chrome.runtime.sendMessage(payload, (resp) => {
          if (chrome.runtime.lastError) {
            resolve({ ok: false, unlocked: false, message: chrome.runtime.lastError.message });
          } else {
            resolve(resp || { ok: false, unlocked: false, message: "No response from MyPass." });
          }
        });
      } catch (err) {
        resolve({ ok: false, unlocked: false, message: err.message });
      }
    });
  }

  async function showInlinePopup(target) {
    activeInput = target;
    removePopup();

    const popup = document.createElement("div");
    popup.className = "mypass-inline-popup";
    popup.addEventListener("mousedown", (e) => {
      // Keep popup open when clicking inside it
      if (e.target.tagName !== "INPUT") {
        e.preventDefault();
      }
    });

    const header = document.createElement("div");
    header.className = "mypass-inline-header";

    const brand = document.createElement("div");
    brand.className = "mypass-inline-brand";
    brand.innerHTML = `<span class="mypass-inline-logo">M</span><span>MyPass Autofill</span>`;

    const closeBtn = document.createElement("button");
    closeBtn.className = "mypass-inline-close";
    closeBtn.type = "button";
    closeBtn.textContent = "×";
    closeBtn.addEventListener("click", removePopup);

    header.append(brand, closeBtn);

    const body = document.createElement("div");
    body.className = "mypass-inline-body";
    body.innerHTML = `<div class="mypass-status-msg">Checking MyPass vault...</div>`;

    popup.append(header, body);
    document.documentElement.appendChild(popup);
    positionPopup(popup, target);
    activePopup = popup;

    const domain = window.location.hostname;
    const resp = await sendMessage({ action: "query", domain });

    if (activePopup !== popup) return;

    if (!resp.unlocked) {
      renderUnlockForm(body, target, resp.message);
      return;
    }

    renderEntries(body, target, domain, resp.entries || []);
  }

  function renderUnlockForm(container, target, initialMsg) {
    container.innerHTML = "";
    const form = document.createElement("form");
    form.className = "mypass-unlock-form";

    const pwInput = document.createElement("input");
    pwInput.type = "password";
    pwInput.className = "mypass-unlock-input";
    pwInput.placeholder = "Enter MyPass master password...";

    const errBox = document.createElement("div");
    errBox.className = "mypass-error-msg";
    if (initialMsg && !initialMsg.toLowerCase().includes("locked")) {
      errBox.textContent = initialMsg;
    }

    const submitBtn = document.createElement("button");
    submitBtn.type = "submit";
    submitBtn.className = "mypass-primary-btn";
    submitBtn.textContent = "Unlock MyPass Vault";

    form.addEventListener("submit", async (e) => {
      e.preventDefault();
      errBox.textContent = "";
      submitBtn.disabled = true;
      submitBtn.textContent = "Unlocking...";
      const res = await sendMessage({ action: "unlock", master_password: pwInput.value });
      if (res.ok && res.unlocked) {
        showInlinePopup(target);
      } else {
        errBox.textContent = res.message || "Incorrect master password.";
        submitBtn.disabled = false;
        submitBtn.textContent = "Unlock MyPass Vault";
      }
    });

    form.append(pwInput, errBox, submitBtn);
    container.appendChild(form);
  }

  function renderEntries(container, target, domain, entries) {
    container.innerHTML = "";
    if (entries.length === 0) {
      const empty = document.createElement("div");
      empty.className = "mypass-status-msg";
      empty.textContent = `No saved logins for ${domain}.`;
      container.appendChild(empty);
      return;
    }

    for (const entry of entries) {
      const btn = document.createElement("button");
      btn.type = "button";
      btn.className = "mypass-entry-btn";

      const avatar = document.createElement("span");
      avatar.className = "mypass-entry-avatar";
      avatar.textContent = (entry.title || "?").charAt(0).toUpperCase();

      const meta = document.createElement("div");
      meta.className = "mypass-entry-meta";

      const title = document.createElement("div");
      title.className = "mypass-entry-title";
      title.textContent = entry.title;

      const user = document.createElement("div");
      user.className = "mypass-entry-user";
      user.textContent = entry.username || domain;

      meta.append(title, user);
      btn.append(avatar, meta);

      if (entry.has_totp) {
        const badge = document.createElement("span");
        badge.className = "mypass-2fa-tag";
        badge.textContent = "2FA";
        btn.appendChild(badge);
      }

      btn.addEventListener("click", async () => {
        const res = await sendMessage({ action: "get_secret", id: entry.id, domain });
        if (res.ok && res.secret) {
          const { userField, passField } = findFormPair(target);
          if (userField && res.secret.username) {
            setNativeValue(userField, res.secret.username);
          }
          if (passField && res.secret.password) {
            setNativeValue(passField, res.secret.password);
          }
          if (res.secret.totp_code && navigator.clipboard) {
            navigator.clipboard.writeText(res.secret.totp_code).catch(() => {});
          }
          removePopup();
        }
      });

      container.appendChild(btn);
    }
  }

  function showSaveToast(username, password) {
    if (saveToast) saveToast.remove();
    const domain = window.location.hostname;
    const title = domain.replace(/^www\./, "");

    const toast = document.createElement("div");
    toast.className = "mypass-save-toast";

    const header = document.createElement("div");
    header.className = "mypass-inline-brand";
    header.innerHTML = `<span class="mypass-inline-logo">M</span><span>Save password to MyPass?</span>`;

    const desc = document.createElement("div");
    desc.className = "mypass-entry-user";
    desc.style.marginTop = "6px";
    desc.textContent = `${title} • ${username}`;

    const actions = document.createElement("div");
    actions.className = "mypass-save-actions";

    const laterBtn = document.createElement("button");
    laterBtn.type = "button";
    laterBtn.className = "mypass-secondary-btn";
    laterBtn.textContent = "Not now";
    laterBtn.addEventListener("click", () => toast.remove());

    const saveBtn = document.createElement("button");
    saveBtn.type = "button";
    saveBtn.className = "mypass-primary-btn";
    saveBtn.textContent = "Save";
    saveBtn.addEventListener("click", async () => {
      saveBtn.disabled = true;
      saveBtn.textContent = "Saving...";
      const res = await sendMessage({
        action: "save",
        title,
        username,
        password,
        url: window.location.origin,
      });
      if (res.ok) {
        toast.remove();
      } else {
        desc.textContent = res.message || "Unlock MyPass first to save.";
        saveBtn.disabled = false;
        saveBtn.textContent = "Save";
      }
    });

    actions.append(laterBtn, saveBtn);
    toast.append(header, desc, actions);
    document.documentElement.appendChild(toast);
    saveToast = toast;
  }

  // Trigger inline popup automatically when focusing any email/username/password input
  document.addEventListener(
    "focusin",
    (e) => {
      const target = e.target;
      if (activePopup && activePopup.contains(target)) return;
      if (isCredentialField(target)) {
        showInlinePopup(target);
      } else {
        removePopup();
      }
    },
    true
  );

  // Close popup when clicking outside or pressing Escape
  document.addEventListener("mousedown", (e) => {
    if (activePopup && !activePopup.contains(e.target) && e.target !== activeInput) {
      removePopup();
    }
  });

  document.addEventListener("keydown", (e) => {
    if (e.key === "Escape") {
      removePopup();
    }
  });

  // Offer to save credentials on form submit
  document.addEventListener(
    "submit",
    (e) => {
      const form = e.target;
      if (!(form instanceof HTMLFormElement)) return;
      const inputs = Array.from(form.querySelectorAll("input"));
      const pass = inputs.find((i) => isPasswordField(i) && i.value.length > 0);
      if (!pass) return;
      const user = inputs.find((i) => isUsernameOrEmailField(i) && i.value.trim().length > 0);
      if (user) {
        showSaveToast(user.value.trim(), pass.value);
      }
    },
    true
  );

  // Allow toolbar popup to request filling the active tab
  chrome.runtime.onMessage.addListener((msg, _sender, sendResponse) => {
    if (msg && msg.type === "MYPASS_FILL_TAB" && msg.secret) {
      const target =
        activeInput ||
        Array.from(document.querySelectorAll("input")).find(isCredentialField) ||
        null;
      if (target) {
        const { userField, passField } = findFormPair(target);
        if (userField && msg.secret.username) setNativeValue(userField, msg.secret.username);
        if (passField && msg.secret.password) setNativeValue(passField, msg.secret.password);
        sendResponse({ filled: true });
      } else {
        sendResponse({ filled: false });
      }
    }
    return false;
  });
})();
