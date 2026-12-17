// MyPass Inline Credential Detector & Autofill Popup (Google Password Manager style)
(() => {
  let activePopup = null;
  let activeInput = null;
  let saveToast = null;
  let isAutofilling = false;
  let lastAutofilled = null;
  let typedUsername = "";
  let typedPassword = "";
  let currentTheme = { dark_mode: false, accent: "coral" };

  function applyThemeToElement(el) {
    if (!el || !currentTheme) return;
    el.setAttribute("data-mypass-accent", currentTheme.accent || "coral");
    el.setAttribute("data-mypass-dark", currentTheme.dark_mode ? "true" : "false");
  }

  function updateThemeFromResponse(resp) {
    if (resp && resp.theme) {
      currentTheme = {
        dark_mode: Boolean(resp.theme.dark_mode),
        accent: resp.theme.accent || "coral",
      };
      if (activePopup) applyThemeToElement(activePopup);
      if (saveToast) applyThemeToElement(saveToast);
    }
  }

  function queryAllInputs(root = document) {
    const results = [];
    const walk = (node) => {
      if (!node) return;
      if (node.querySelectorAll) {
        const inputs = node.querySelectorAll("input");
        for (const inp of inputs) results.push(inp);
        const all = node.querySelectorAll("*");
        for (const el of all) {
          if (el.shadowRoot) walk(el.shadowRoot);
        }
      }
    };
    walk(root);
    return results;
  }

  function isVisible(el, allowReadOnly = false) {
    if (!el || el.disabled || (!allowReadOnly && el.readOnly)) return false;
    const style = window.getComputedStyle(el);
    if (
      style.display === "none" ||
      style.visibility === "hidden" ||
      parseFloat(style.opacity) === 0
    ) {
      return false;
    }
    const rect = el.getBoundingClientRect();
    if (rect.width < 8 || rect.height < 8) return false;
    if (rect.right <= 0 || rect.bottom <= 0) return false;
    return true;
  }

  function isPasswordField(el) {
    if (!el || el.tagName !== "INPUT") return false;
    const type = (el.type || "").toLowerCase();
    if (type === "password") return true;
    const ac = (el.autocomplete || "").toLowerCase();
    if (ac.includes("current-password") || ac.includes("new-password")) return true;
    if (type === "text") {
      const hint = `${el.name || ""} ${el.id || ""} ${el.placeholder || ""}`.toLowerCase();
      if (/(^|[^a-z])(password|passwd|passcode)([^a-z]|$)/.test(hint)) return true;
    }
    return false;
  }

  function isUsernameOrEmailField(el) {
    if (!el || el.tagName !== "INPUT" || isPasswordField(el)) return false;
    const type = (el.type || "text").toLowerCase();
    if (!["text", "email", "tel"].includes(type)) return false;
    if (type === "email") return true;

    const ac = (el.autocomplete || "").toLowerCase();
    if (ac.includes("username") || ac.includes("email")) return true;

    const hint = `${el.name || ""} ${el.id || ""} ${el.placeholder || ""}`.toLowerCase();
    return /(user|email|login|account|identifier|handle)/.test(hint);
  }

  function isCredentialField(el) {
    return (
      (isPasswordField(el) && isVisible(el, true)) ||
      (isUsernameOrEmailField(el) && isVisible(el, false))
    );
  }

  function pickClosest(candidates, reference) {
    if (!candidates.length) return null;
    if (!reference || candidates.length === 1) return candidates[0];
    const refRect = reference.getBoundingClientRect();
    let best = candidates[0];
    let bestDist = Infinity;
    for (const el of candidates) {
      const r = el.getBoundingClientRect();
      const dist = Math.abs(r.top - refRect.top) + Math.abs(r.left - refRect.left) * 0.5;
      if (dist < bestDist) {
        bestDist = dist;
        best = el;
      }
    }
    return best;
  }

  function findFormPair(focused) {
    const formScope = focused.form || focused.closest("form");
    const formAll = formScope ? queryAllInputs(formScope) : [];
    const docAll = queryAllInputs(document);

    const formPass = formAll.filter((i) => isPasswordField(i) && isVisible(i, true));
    const docPass = docAll.filter((i) => isPasswordField(i) && isVisible(i, true));

    let passField = isPasswordField(focused)
      ? focused
      : pickClosest(formPass, focused) || pickClosest(docPass, focused) || null;

    const formInputs = formAll.filter((i) => isVisible(i, false));
    const docInputs = docAll.filter((i) => isVisible(i, false));

    let userField = isUsernameOrEmailField(focused) ? focused : null;
    if (!userField && passField) {
      const pool = formAll.includes(passField) ? formAll : docAll;
      const idx = pool.indexOf(passField);
      for (let i = idx - 1; i >= 0; i--) {
        const cand = pool[i];
        if (
          isVisible(cand, false) &&
          (isUsernameOrEmailField(cand) || cand.type === "text" || cand.type === "email")
        ) {
          userField = cand;
          break;
        }
      }
    }
    if (!userField && !isPasswordField(focused)) {
      userField =
        pickClosest(formInputs.filter(isUsernameOrEmailField), focused) ||
        pickClosest(docInputs.filter(isUsernameOrEmailField), focused) ||
        null;
    }
    return { userField, passField };
  }

  function setNativeValue(input, value) {
    if (!input || value == null) return;
    try {
      input.focus({ preventScroll: true });
    } catch {
      input.focus();
    }

    // Some sites set readonly on password fields until focused; clear it if still set
    if (input.readOnly) {
      input.removeAttribute("readonly");
      input.readOnly = false;
    }

    // 1. Prefer Blink's native editing command so React 18/19 (main-world _valueTracker)
    // and React Hook Form / Formik / Vue / Angular receive genuine native input updates.
    try {
      input.select();
      document.execCommand("insertText", false, value);
    } catch {
      // Fallback below
    }

    // 2. Fallback to native HTMLInputElement value setter if execCommand did not update value
    if (input.value !== value) {
      const setter =
        Object.getOwnPropertyDescriptor(window.HTMLInputElement.prototype, "value")?.set ||
        Object.getOwnPropertyDescriptor(Object.getPrototypeOf(input), "value")?.set;

      if (setter) {
        setter.call(input, value);
      } else {
        input.value = value;
      }
      input.dispatchEvent(new Event("input", { bubbles: true }));
    }

    input.dispatchEvent(new Event("change", { bubbles: true }));
  }

  function fillCredentials(target, secret) {
    if (!secret) return false;
    isAutofilling = true;

    const { userField, passField } = findFormPair(target);
    let filled = false;

    lastAutofilled = {
      username: (secret.username || "").trim(),
      password: secret.password || "",
    };

    if (userField && secret.username) {
      setNativeValue(userField, secret.username);
      filled = true;
    }

    const applyPassword = () => {
      try {
        let pf = passField;
        if ((!pf || !pf.isConnected) && target && target.isConnected) {
          pf = findFormPair(target).passField;
        }
        if (!pf) {
          pf = pickClosest(
            queryAllInputs(document).filter((i) => isPasswordField(i) && isVisible(i, true)),
            target
          );
        }
        if (pf && secret.password) {
          setNativeValue(pf, secret.password);
          // Re-check shortly after in case React Hook Form / Next.js flushed a stale render
          setTimeout(() => {
            if (pf.isConnected && pf.value !== secret.password) {
              setNativeValue(pf, secret.password);
            }
            isAutofilling = false;
          }, 80);
          return;
        }
      } catch {
        // ignore
      }
      isAutofilling = false;
    };

    if (secret.totp_code && navigator.clipboard) {
      navigator.clipboard.writeText(secret.totp_code).catch(() => {});
    }

    if (secret.password) {
      if (userField && secret.username) {
        // Let React flush the username state update before focusing and filling password
        setTimeout(applyPassword, 50);
      } else {
        applyPassword();
      }
      filled = true;
    } else {
      setTimeout(() => {
        isAutofilling = false;
      }, 120);
    }

    return filled;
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
            updateThemeFromResponse(resp);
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

    const domain = window.location.hostname;
    if (!domain) return;

    // Query matching credentials for this exact site BEFORE rendering any popup
    // so sites without saved logins never get an empty dropdown.
    const resp = await sendMessage({ action: "query", domain });
    if (activeInput !== target) return;

    const entries = resp.entries || [];
    if (resp.unlocked && entries.length === 0) {
      return;
    }

    const popup = document.createElement("div");
    popup.className = "mypass-inline-popup";
    applyThemeToElement(popup);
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

    popup.append(header, body);
    document.documentElement.appendChild(popup);
    positionPopup(popup, target);
    activePopup = popup;

    if (!resp.unlocked) {
      renderUnlockForm(body, target, resp.message, Boolean(resp.passkey_available));
      return;
    }

    renderEntries(body, target, domain, entries);
  }

  function renderUnlockForm(container, target, initialMsg, passkeyAvailable) {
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

    if (passkeyAvailable) {
      const pkBtn = document.createElement("button");
      pkBtn.type = "button";
      pkBtn.className = "mypass-secondary-btn";
      pkBtn.textContent = "Unlock with Windows Hello / Passkey";
      pkBtn.addEventListener("click", async () => {
        errBox.textContent = "";
        pkBtn.disabled = true;
        pkBtn.textContent = "Verifying Windows Hello...";
        const res = await sendMessage({ action: "unlock_passkey" });
        if (res.ok && res.unlocked) {
          showInlinePopup(target);
        } else {
          errBox.textContent = res.message || "Windows Hello verification failed.";
          pkBtn.disabled = false;
          pkBtn.textContent = "Unlock with Windows Hello / Passkey";
        }
      });
      form.append(pkBtn);
    }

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
          fillCredentials(target, res.secret);
          removePopup();
        } else {
          const err = document.createElement("div");
          err.className = "mypass-error-msg";
          err.textContent = res.message || "Could not fill credential.";
          container.appendChild(err);
        }
      });

      container.appendChild(btn);
    }
  }

  function showSaveToast(username, password, customTitle, customUrl) {
    if (saveToast) saveToast.remove();
    const domain = window.location.hostname;
    const title = customTitle || domain.replace(/^www\./, "");
    const url = customUrl || window.location.origin;

    const toast = document.createElement("div");
    toast.className = "mypass-save-toast";
    applyThemeToElement(toast);
    sendMessage({ action: "status" });

    const header = document.createElement("div");
    header.className = "mypass-inline-brand";
    header.innerHTML = `<span class="mypass-inline-logo">M</span><span>Save password to MyPass?</span>`;

    const desc = document.createElement("div");
    desc.className = "mypass-entry-user";
    desc.style.marginTop = "6px";
    desc.textContent = `${title} • ${username}`;

    const unlockWrap = document.createElement("div");
    unlockWrap.style.display = "none";
    unlockWrap.style.marginTop = "8px";

    const masterInput = document.createElement("input");
    masterInput.type = "password";
    masterInput.className = "mypass-unlock-input";
    masterInput.placeholder = "Enter MyPass master password to save...";
    unlockWrap.appendChild(masterInput);

    const errMsg = document.createElement("div");
    errMsg.className = "mypass-error-msg";

    const actions = document.createElement("div");
    actions.className = "mypass-save-actions";

    const dismiss = () => {
      toast.remove();
      if (saveToast === toast) saveToast = null;
      sendMessage({ type: "MYPASS_CLEAR_PENDING_SAVE" });
    };

    const laterBtn = document.createElement("button");
    laterBtn.type = "button";
    laterBtn.className = "mypass-secondary-btn";
    laterBtn.textContent = "Not now";
    laterBtn.addEventListener("click", dismiss);

    const saveBtn = document.createElement("button");
    saveBtn.type = "button";
    saveBtn.className = "mypass-primary-btn";
    saveBtn.textContent = "Save";

    const performSave = async () => {
      errMsg.textContent = "";
      saveBtn.disabled = true;
      saveBtn.textContent = "Saving...";

      if (unlockWrap.style.display !== "none" && masterInput.value) {
        const unlockRes = await sendMessage({
          action: "unlock",
          master_password: masterInput.value,
        });
        if (!unlockRes.ok || !unlockRes.unlocked) {
          errMsg.textContent = unlockRes.message || "Incorrect master password.";
          saveBtn.disabled = false;
          saveBtn.textContent = "Unlock & Save";
          return;
        }
      }

      const res = await sendMessage({
        action: "save",
        title,
        username,
        password,
        url,
      });
      if (res.ok) {
        dismiss();
      } else if (!res.unlocked) {
        unlockWrap.style.display = "block";
        masterInput.focus();
        errMsg.textContent = "Vault is locked — enter master password to save.";
        saveBtn.disabled = false;
        saveBtn.textContent = "Unlock & Save";
      } else {
        errMsg.textContent = res.message || "Could not save to MyPass.";
        saveBtn.disabled = false;
        saveBtn.textContent = "Save";
      }
    };

    saveBtn.addEventListener("click", performSave);
    masterInput.addEventListener("keydown", (e) => {
      if (e.key === "Enter") {
        e.preventDefault();
        performSave();
      }
    });

    actions.append(laterBtn, saveBtn);
    toast.append(header, desc, unlockWrap, errMsg, actions);
    document.documentElement.appendChild(toast);
    saveToast = toast;
  }

  function extractFormCredentials(scope) {
    const inputs = queryAllInputs(scope || document);
    const passEl =
      inputs.find((i) => isPasswordField(i) && i.value && i.value.length > 0) || null;
    const password = passEl ? passEl.value : typedPassword;
    if (!password) return null;

    const userEl =
      inputs.find((i) => isUsernameOrEmailField(i) && i.value && i.value.trim().length > 0) ||
      null;
    const username = (userEl ? userEl.value.trim() : typedUsername.trim()) || "";
    if (!username) return null;

    return { username, password };
  }

  function captureAndPromptSave(scope) {
    const creds = extractFormCredentials(scope);
    if (!creds) return;

    // Skip prompting if the user just autofilled the exact same saved credential
    if (
      lastAutofilled &&
      lastAutofilled.username.toLowerCase() === creds.username.toLowerCase() &&
      lastAutofilled.password === creds.password
    ) {
      return;
    }

    const hostname = window.location.hostname;
    const title = hostname.replace(/^www\./, "");
    const url = window.location.origin;

    // Stage in service worker so the prompt survives post-login redirects
    sendMessage({
      type: "MYPASS_STAGE_SAVE",
      title,
      username: creds.username,
      password: creds.password,
      url,
      hostname,
    });

    showSaveToast(creds.username, creds.password, title, url);
  }

  // Track user-typed credentials so SPA / multi-step / non-form logins are captured too
  document.addEventListener(
    "input",
    (e) => {
      if (isAutofilling) return;
      const el = e.target;
      if (!el || el.tagName !== "INPUT") return;
      if (activePopup && activePopup.contains(el)) return;
      if (saveToast && saveToast.contains(el)) return;

      if (isPasswordField(el)) {
        typedPassword = el.value || "";
      } else if (isUsernameOrEmailField(el)) {
        typedUsername = (el.value || "").trim();
      }
    },
    true
  );

  // Trigger inline popup automatically when focusing any email/username/password input
  document.addEventListener(
    "focusin",
    (e) => {
      if (isAutofilling) return;
      const target = e.target;
      if (activePopup && activePopup.contains(target)) return;
      if (saveToast && saveToast.contains(target)) return;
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
    } else if (e.key === "Enter" && isPasswordField(e.target)) {
      captureAndPromptSave(e.target.form || e.target.closest("form") || document);
    }
  });

  // Offer to save credentials on native form submit
  document.addEventListener(
    "submit",
    (e) => {
      const form = e.target;
      if (!(form instanceof HTMLFormElement)) return;
      captureAndPromptSave(form);
    },
    true
  );

  // Also detect SPA button-click logins that do not trigger a native form submit
  document.addEventListener(
    "click",
    (e) => {
      if (activePopup && activePopup.contains(e.target)) return;
      if (saveToast && saveToast.contains(e.target)) return;
      const btn = e.target && e.target.closest ? e.target.closest("button, input[type='submit']") : null;
      if (!btn) return;
      const btnType = (btn.getAttribute("type") || "").toLowerCase();
      const btnText = (btn.textContent || btn.value || "").toLowerCase();
      const looksLikeSubmit =
        btnType === "submit" ||
        /(sign\s*in|log\s*in|login|submit|continue|create\s*account|register|sign\s*up)/.test(
          btnText
        );
      if (looksLikeSubmit) {
        captureAndPromptSave(btn.form || btn.closest("form") || document);
      }
    },
    true
  );

  // If the previous page redirected right after login, re-show the Save toast here
  sendMessage({
    type: "MYPASS_GET_PENDING_SAVE",
    hostname: window.location.hostname,
  }).then((resp) => {
    if (resp && resp.pending && resp.pending.username && resp.pending.password) {
      showSaveToast(
        resp.pending.username,
        resp.pending.password,
        resp.pending.title,
        resp.pending.url
      );
    }
  });

  // Allow toolbar popup to request filling the active tab
  chrome.runtime.onMessage.addListener((msg, _sender, sendResponse) => {
    if (msg && msg.type === "MYPASS_FILL_TAB" && msg.secret) {
      const target =
        activeInput ||
        queryAllInputs(document).find(isCredentialField) ||
        null;
      if (target) {
        const filled = fillCredentials(target, msg.secret);
        sendResponse({ filled });
      } else {
        sendResponse({ filled: false });
      }
    }
    return false;
  });
})();
