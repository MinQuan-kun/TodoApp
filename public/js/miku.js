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
  let isOpen = false;
  let chatHistory = [];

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
    if (!msg) {
      evt.preventDefault();
      return;
    }
    evt.detail.parameters.message = msg;
    evt.detail.parameters.history = JSON.stringify(chatHistory.slice(-4));
    messagesEl.appendChild(renderTurnNode("user", msg));
    scrollToBottom();
    mikuForm.dataset.pendingUserMsg = msg;
    mikuInput.value = "";
    if (mikuSubmitBtn) mikuSubmitBtn.disabled = true;
  });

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
    scrollToBottom();
  });

  mikuForm.addEventListener("htmx:afterRequest", function () {
    if (mikuSubmitBtn) mikuSubmitBtn.disabled = false;
  });

  mikuForm.addEventListener("htmx:responseError", function () {
    delete mikuForm.dataset.pendingUserMsg;
    messagesEl.appendChild(
      renderTurnNode("model", "Miku không kết nối được với máy chủ rồi... 😿")
    );
    scrollToBottom();
  });
})();
