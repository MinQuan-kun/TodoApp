(function () {
  // 1. Sync client timezone offset cookie (e.g. -420 for GMT+7)
  const tzOffset = String(new Date().getTimezoneOffset());
  const cookieMatch = document.cookie.match(/(?:^|;\s*)tz_offset=([^;]+)/);
  if (!cookieMatch || cookieMatch[1] !== tzOffset) {
    document.cookie = `tz_offset=${tzOffset}; Path=/; Max-Age=31536000; SameSite=Lax`;
  }

  // 2. Toast notifications (from HX-Trigger showToast or local actions)
  const toastContainer = document.getElementById("toast-container");
  function showToast(message, type = "success") {
    if (!toastContainer || !message) return;
    const el = document.createElement("div");
    const colorClass =
      type === "error"
        ? "bg-red-50 border-red-200 text-red-700"
        : type === "info"
        ? "bg-sky-50 border-sky-200 text-sky-700"
        : "bg-emerald-50 border-emerald-200 text-emerald-700";

    el.className = `pointer-events-auto rounded-xl border px-4 py-3 text-sm font-medium shadow-custom-md animate-fade-in ${colorClass}`;
    el.textContent = message;
    toastContainer.appendChild(el);
    setTimeout(() => {
      el.style.opacity = "0";
      el.style.transition = "opacity 0.25s ease";
      setTimeout(() => el.remove(), 260);
    }, 3200);
  }

  document.body.addEventListener("showToast", function (evt) {
    if (evt.detail && evt.detail.message) {
      showToast(evt.detail.message, evt.detail.type || "success");
    }
  });

  // Copy-to-clipboard buttons (Recovery Code)
  document.addEventListener("click", function (evt) {
    const copyBtn = evt.target.closest("[data-copy-text]");
    if (copyBtn) {
      const text = copyBtn.getAttribute("data-copy-text") || "";
      if (text && navigator.clipboard) {
        navigator.clipboard.writeText(text).then(() => {
          showToast("Đã sao chép mã khôi phục!", "info");
        });
      }
      return;
    }
  });

  // Clear add-task inputs after successful HTMX POST & sync project options after swaps
  document.body.addEventListener("htmx:afterRequest", function (evt) {
    const elt = evt.detail.elt;
    if (elt && elt.id === "add-task-form" && evt.detail.successful) {
      const input = document.getElementById("new-task-title");
      if (input) input.value = "";
      const dueInput = elt.querySelector('input[name="due_at"]');
      if (dueInput) dueInput.value = "";
      const tagsInput = elt.querySelector('input[name="tags"]');
      if (tagsInput) tagsInput.value = "";
      const notesInput = elt.querySelector('textarea[name="notes"]');
      if (notesInput) notesInput.value = "";
      const subtasksInput = elt.querySelector('textarea[name="subtasks"]');
      if (subtasksInput) subtasksInput.value = "";
    }
  });

  document.body.addEventListener("htmx:afterSwap", function () {
    const targetSelect = document.getElementById("add-task-project");
    const syncSource = document.getElementById("ws-projects-sync");
    const activeProject = document.getElementById("ws-project");
    if (targetSelect && syncSource) {
      const prev = activeProject ? activeProject.value : targetSelect.value;
      targetSelect.innerHTML = syncSource.innerHTML;
      if (prev) targetSelect.value = prev;
    }
  });

  // 3. Inline TaskCard editing delegation (works after HTMX swaps)
  document.addEventListener("click", function (evt) {
    const editBtn = evt.target.closest("[data-start-edit]");
    if (editBtn) {
      const card = editBtn.closest("[data-task-card]");
      if (!card) return;
      const titleEl = card.querySelector("[data-task-title]");
      const form = card.querySelector("[data-task-edit-form]");
      const input = form && form.querySelector('input[name="title"]');
      if (titleEl && form && input) {
        titleEl.classList.add("hidden");
        form.classList.remove("hidden");
        input.focus();
        input.setSelectionRange(input.value.length, input.value.length);
      }
      return;
    }

    const cancelBtn = evt.target.closest("[data-cancel-edit]");
    if (cancelBtn) {
      const card = cancelBtn.closest("[data-task-card]");
      if (!card) return;
      const titleEl = card.querySelector("[data-task-title]");
      const titleP = titleEl && titleEl.querySelector("p");
      const form = card.querySelector("[data-task-edit-form]");
      const input = form && form.querySelector('input[name="title"]');
      if (titleEl && form && input) {
        if (titleP) input.value = titleP.textContent.trim();
        form.classList.add("hidden");
        titleEl.classList.remove("hidden");
      }
    }
  });

  document.addEventListener("keydown", function (evt) {
    if (evt.key === "Escape") {
      const form = evt.target.closest("[data-task-edit-form]");
      if (form) {
        const cancel = form.querySelector("[data-cancel-edit]");
        if (cancel) cancel.click();
      }
    }
  });

  // 4. Miku Chatbot Widget + sessionStorage persistence
  const drawer = document.getElementById("miku-drawer");
  const toggleBtn = document.getElementById("miku-toggle-btn");
  const closeBtn = document.getElementById("miku-close-btn");
  const clearBtn = document.getElementById("miku-clear-btn");
  const bubble = document.getElementById("miku-bubble");
  const messagesEl = document.getElementById("miku-messages");
  const mikuForm = document.getElementById("miku-form");
  const mikuInput = document.getElementById("miku-input");
  const historyInput = document.getElementById("miku-history-input");

  if (!drawer || !toggleBtn || !messagesEl || !mikuForm) return;

  const STORAGE_KEY = "todoapp_miku_chat_v1";
  const KEY_MODE_STORAGE = "todoapp_gemini_mode_v1";
  const CUSTOM_KEY_STORAGE = "todoapp_custom_gemini_key_v1";
  let isOpen = false;
  let chatHistory = [];

  const keyBtn = document.getElementById("miku-key-btn");
  const keyPanel = document.getElementById("miku-key-panel");
  const customKeyBox = document.getElementById("miku-custom-key-box");
  const customKeyInput = document.getElementById("miku-custom-key-input");
  const customKeySave = document.getElementById("miku-custom-key-save");
  const customKeyClear = document.getElementById("miku-custom-key-clear");
  const modeBtns = document.querySelectorAll("[data-gemini-mode]");

  function getGeminiMode() {
    try {
      return localStorage.getItem(KEY_MODE_STORAGE) === "custom" ? "custom" : "system";
    } catch (_) {
      return "system";
    }
  }

  function getCustomGeminiKey() {
    try {
      return (localStorage.getItem(CUSTOM_KEY_STORAGE) || "").trim();
    } catch (_) {
      return "";
    }
  }

  function refreshKeyUi() {
    const mode = getGeminiMode();
    const savedKey = getCustomGeminiKey();
    modeBtns.forEach((btn) => {
      const isSelected = btn.getAttribute("data-gemini-mode") === mode;
      btn.className = isSelected
        ? "flex-1 py-1 rounded-md font-semibold border border-teal-500 bg-teal-500 text-white cursor-pointer"
        : "flex-1 py-1 rounded-md font-semibold border border-teal-200 bg-white text-slate-600 hover:bg-teal-50 cursor-pointer";
    });
    if (customKeyBox) {
      customKeyBox.classList.toggle("hidden", mode !== "custom");
    }
    if (customKeyInput && document.activeElement !== customKeyInput) {
      customKeyInput.value = savedKey;
    }
    if (keyBtn) {
      keyBtn.textContent = mode === "custom" && savedKey ? "🔑 Key riêng" : "🔑 Key";
    }
  }

  if (keyBtn && keyPanel) {
    keyBtn.addEventListener("click", () => keyPanel.classList.toggle("hidden"));
    modeBtns.forEach((btn) => {
      btn.addEventListener("click", () => {
        const nextMode = btn.getAttribute("data-gemini-mode") === "custom" ? "custom" : "system";
        try {
          localStorage.setItem(KEY_MODE_STORAGE, nextMode);
        } catch (_) {}
        refreshKeyUi();
      });
    });
    if (customKeySave && customKeyInput) {
      customKeySave.addEventListener("click", () => {
        const val = customKeyInput.value.trim();
        if (!val) {
          showToast("Vui lòng nhập Gemini API Token.", "error");
          return;
        }
        try {
          localStorage.setItem(CUSTOM_KEY_STORAGE, val);
          localStorage.setItem(KEY_MODE_STORAGE, "custom");
        } catch (_) {}
        refreshKeyUi();
        showToast("Đã lưu Gemini Key cá nhân trên trình duyệt này.", "success");
      });
    }
    if (customKeyClear) {
      customKeyClear.addEventListener("click", () => {
        try {
          localStorage.removeItem(CUSTOM_KEY_STORAGE);
          localStorage.setItem(KEY_MODE_STORAGE, "system");
        } catch (_) {}
        if (customKeyInput) customKeyInput.value = "";
        refreshKeyUi();
        showToast("Đã xoá key cá nhân, chuyển về Miku hệ thống.", "info");
      });
    }
    refreshKeyUi();
  }

  function escapeHtml(str) {
    return str
      .replace(/&/g, "&amp;")
      .replace(/</g, "&lt;")
      .replace(/>/g, "&gt;")
      .replace(/"/g, "&quot;")
      .replace(/'/g, "&#x27;");
  }

  function formatBold(text) {
    return escapeHtml(text).replace(
      /\*\*([^*\n]+)\*\*/g,
      '<strong class="font-bold text-indigo-600">$1</strong>'
    );
  }

  function scrollToBottom() {
    messagesEl.scrollTop = messagesEl.scrollHeight;
  }

  function syncHistoryField() {
    if (historyInput) {
      historyInput.value = JSON.stringify(chatHistory.slice(-4));
    }
  }

  function saveHistory() {
    try {
      sessionStorage.setItem(STORAGE_KEY, JSON.stringify(chatHistory.slice(-30)));
    } catch (_) {}
    syncHistoryField();
  }

  function renderTurnNode(role, text) {
    const wrapper = document.createElement("div");
    if (role === "user") {
      wrapper.className = "flex justify-end";
      const bubbleDiv = document.createElement("div");
      bubbleDiv.className =
        "max-w-[85%] p-3 text-sm rounded-xl shadow-sm whitespace-pre-wrap bg-teal-500 text-white rounded-tr-none";
      bubbleDiv.textContent = text;
      wrapper.appendChild(bubbleDiv);
    } else {
      wrapper.className = "flex justify-start";
      const bubbleDiv = document.createElement("div");
      bubbleDiv.className =
        "max-w-[85%] p-3 text-sm rounded-xl shadow-sm whitespace-pre-wrap bg-white text-gray-800 border border-teal-100 rounded-tl-none";
      bubbleDiv.innerHTML = formatBold(text);
      wrapper.appendChild(bubbleDiv);
    }
    return wrapper;
  }

  // Restore saved chat turns
  try {
    const saved = JSON.parse(sessionStorage.getItem(STORAGE_KEY) || "[]");
    if (Array.isArray(saved) && saved.length > 0) {
      chatHistory = saved.filter(
        (m) => m && (m.role === "user" || m.role === "model") && typeof m.text === "string"
      );
      for (const turn of chatHistory) {
        messagesEl.appendChild(renderTurnNode(turn.role, turn.text));
      }
      syncHistoryField();
    }
  } catch (_) {}

  function setDrawerOpen(nextOpen) {
    isOpen = nextOpen;
    if (isOpen) {
      drawer.classList.remove("hidden");
      drawer.classList.add("flex");
      toggleBtn.classList.add("ring-4", "ring-teal-400");
      if (bubble) {
        bubble.classList.remove("scale-100", "opacity-100");
        bubble.classList.add("scale-0", "opacity-0");
      }
      scrollToBottom();
      setTimeout(() => mikuInput && mikuInput.focus(), 50);
    } else {
      drawer.classList.add("hidden");
      drawer.classList.remove("flex");
      toggleBtn.classList.remove("ring-4", "ring-teal-400");
    }
  }

  toggleBtn.addEventListener("click", () => setDrawerOpen(!isOpen));
  if (closeBtn) closeBtn.addEventListener("click", () => setDrawerOpen(false));

  if (clearBtn) {
    clearBtn.addEventListener("click", () => {
      chatHistory = [];
      saveHistory();
      const children = Array.from(messagesEl.children);
      for (const child of children) {
        if (!child.hasAttribute("data-default-greeting")) {
          child.remove();
        }
      }
      showToast("Đã làm mới cuộc trò chuyện với Miku.", "info");
    });
  }

  // Speech bubble bounce reminder
  if (bubble) {
    setTimeout(() => {
      if (!isOpen) {
        bubble.classList.remove("scale-0", "opacity-0");
        bubble.classList.add("scale-100", "opacity-100");
        setTimeout(() => {
          bubble.classList.remove("scale-100", "opacity-100");
          bubble.classList.add("scale-0", "opacity-0");
        }, 4000);
      }
    }, 2000);

    setInterval(() => {
      if (!isOpen) {
        bubble.classList.remove("scale-0", "opacity-0");
        bubble.classList.add("scale-100", "opacity-100");
        setTimeout(() => {
          bubble.classList.remove("scale-100", "opacity-100");
          bubble.classList.add("scale-0", "opacity-0");
        }, 4000);
      }
    }, 15000);
  }

  // Before HTMX submits /chat, attach latest history, show user bubble, and prevent duplicate sends
  const mikuSubmitBtn = mikuForm.querySelector('button[type="submit"]');
  mikuForm.addEventListener("htmx:configRequest", function (evt) {
    const msg = (mikuInput.value || "").trim();
    if (!navigator.onLine) { evt.preventDefault(); showToast("Miku đang ngoại tuyến. Bản nháp được giữ lại.", "info"); return; }
    if (!msg) {
      evt.preventDefault();
      return;
    }
    if (getGeminiMode() === "custom") {
      const k = getCustomGeminiKey();
      if (!k) {
        evt.preventDefault();
        if (keyPanel) keyPanel.classList.remove("hidden");
        showToast("Bạn đang chọn Key cá nhân — hãy nhập & lưu Gemini Token trước nhé!", "error");
        return;
      }
      evt.detail.headers["X-Gemini-Api-Key"] = k;
    }
    evt.detail.parameters.message = msg;
    evt.detail.parameters.history = JSON.stringify(chatHistory.slice(-4));
    messagesEl.appendChild(renderTurnNode("user", msg));
    scrollToBottom();
    mikuForm.dataset.pendingUserMsg = msg;
    mikuInput.value = "";
    if (mikuSubmitBtn) mikuSubmitBtn.disabled = true;
  });

  // Account drawer and the basic HTMX workspace also require explicit approval.
  function renderApproval(node) {
    const proposal = JSON.parse(node.dataset.proposal);
    delete node.dataset.proposal;
    const names = { create_task: "Thêm", update_task: "Sửa", delete_task: "Xóa" };
    const fields = { title: "Tên", priority: "Ưu tiên", status: "Trạng thái", due_at: "Hạn", notes: "Ghi chú", subtasks: "Checklist", tags: "Nhãn", recurrence: "Lặp", project_name: "Danh mục" };
    const boxes = proposal.items.map(({action, args, before}) => {
      const label = document.createElement("label");
      const box = document.createElement("input");
      box.type = "checkbox";
      box.checked = action !== "delete_task";
      label.className = "block my-2";
      label.append(box, " " + names[action] + " · " + (before?.title || args.title));
      for (const [k, value] of Object.entries(args)) {
        if (!Object.hasOwn(fields,k) || (k === "title" && !before)) continue;
        const display = k === "due_at" && value ? new Date(value).toLocaleString("vi-VN") : String(value || "Bỏ");
        label.append(document.createElement("br"), fields[k] + " · " + display);
      }
      node.append(label);
      return box;
    });
    const cancel = document.createElement("button"), apply = document.createElement("button");
    cancel.textContent = "Hủy";
    apply.textContent = "Áp dụng";
    cancel.className = apply.className = "p-2 font-bold text-teal-700";
    node.append(cancel, apply);
    async function submit(selected) {
      cancel.disabled = apply.disabled = true;
      try {
        const response = await fetch("/api/chat/confirm", {
          method: "POST", headers: {"Content-Type":"application/json"},
          body: JSON.stringify({id:proposal.id, selected})
        });
        const result = await response.json();
        if (!response.ok && response.status !== 409) throw Error(result.error);
        node.textContent = result.reply_text || result.error;
        if (result.tasks_mutated) document.body.dispatchEvent(new CustomEvent("tasksChanged"));
      } catch {
        cancel.disabled = apply.disabled = false;
        showToast("Không thể xác nhận. Hãy kiểm tra kết nối.","error");
      }
    }
    cancel.onclick = () => submit([]);
    apply.onclick = () => {
      const selected = boxes.flatMap((box,i)=>box.checked ? [i] : []);
      if (selected.length) submit(selected);
    };
  }

  // After HTMX swaps Miku response into #miku-messages, save both turns to sessionStorage
  messagesEl.addEventListener("htmx:afterSwap", function () {
    const pendingMsg = mikuForm.dataset.pendingUserMsg || "";
    delete mikuForm.dataset.pendingUserMsg;
    if (pendingMsg) {
      chatHistory.push({ role: "user", text: pendingMsg });
    }
    const lastModelNode = messagesEl.querySelector('[data-miku-turn="model"]:last-of-type');
    if (lastModelNode) {
      const replyText = lastModelNode.textContent || "";
      if (replyText) {
        chatHistory.push({ role: "model", text: replyText });
      }
    }
    saveHistory();
    messagesEl.querySelectorAll("[data-proposal]").forEach(renderApproval);
    scrollToBottom();
  });

  mikuForm.addEventListener("htmx:afterRequest", function (evt) {
    if (evt.detail.failed && !mikuInput.value) mikuInput.value = mikuForm.dataset.pendingUserMsg || "";
    if (mikuSubmitBtn) mikuSubmitBtn.disabled = false;
  });

  mikuForm.addEventListener("htmx:responseError", function () {
    if (!mikuInput.value) mikuInput.value = mikuForm.dataset.pendingUserMsg || "";
    delete mikuForm.dataset.pendingUserMsg;
    messagesEl.appendChild(
      renderTurnNode("model", "Miku không kết nối được với máy chủ rồi... 😿")
    );
    scrollToBottom();
  });
})();
