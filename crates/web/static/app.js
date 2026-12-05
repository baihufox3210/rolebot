// Rolebot dashboard — dependency-free single-page app.
// Views: landing (signed out), server list (#/), server workbench (#/g/:id).

"use strict";

// ------------------------------------------------------------------ helpers

/** Build DOM without innerHTML so user and Discord text is never parsed as HTML. */
function h(tag, attrs, ...children) {
  const el = document.createElement(tag);
  for (const [k, v] of Object.entries(attrs || {})) {
    if (v == null || v === false) continue;
    if (k === "class") el.className = v;
    else if (k === "style") {
      for (const [prop, val] of Object.entries(v)) {
        if (prop.startsWith("--")) el.style.setProperty(prop, val);
        else el.style[prop] = val;
      }
    } else if (k.startsWith("on")) el.addEventListener(k.slice(2), v);
    else if (k in el && typeof v !== "string") el[k] = v;
    else el.setAttribute(k, v === true ? "" : v);
  }
  for (const c of children.flat(Infinity)) {
    if (c == null || c === false) continue;
    el.append(c instanceof Node ? c : document.createTextNode(String(c)));
  }
  return el;
}

const ICONS = {
  back: '<path d="M10 4 6 8l4 4"/>',
  plus: '<path d="M8 3.5v9M3.5 8h9"/>',
  close: '<path d="m4.5 4.5 7 7m0-7-7 7"/>',
  trash: '<path d="M3 4.5h10M6.5 4.5V3h3v1.5M4.5 4.5l.6 8h5.8l.6-8M7 7v3.5M9 7v3.5"/>',
  smile: '<circle cx="8" cy="8" r="5.75"/><path d="M5.9 9.4c.5.7 1.2 1.1 2.1 1.1s1.6-.4 2.1-1.1"/><circle cx="6.1" cy="6.6" r=".7" fill="currentColor" stroke="none"/><circle cx="9.9" cy="6.6" r=".7" fill="currentColor" stroke="none"/>',
  open: '<path d="M9.5 3.5h3v3M12.5 3.5 7.5 8.5M11 9.5V12a.5.5 0 0 1-.5.5h-6A.5.5 0 0 1 4 12V6a.5.5 0 0 1 .5-.5H7"/>',
  refresh: '<path d="M12.5 8A4.5 4.5 0 1 1 11.2 4.8M12.5 3v2.5H10"/>',
};

/** Static, trusted SVG markup only. */
function icon(name) {
  const svg = document.createElementNS("http://www.w3.org/2000/svg", "svg");
  svg.setAttribute("viewBox", "0 0 16 16");
  svg.setAttribute("class", "icon");
  svg.setAttribute("aria-hidden", "true");
  svg.innerHTML = ICONS[name];
  return svg;
}

class AuthError extends Error {}

async function api(path, options = {}) {
  const res = await fetch("/api" + path, {
    credentials: "same-origin",
    headers: { "Content-Type": "application/json" },
    ...options,
  });
  if (res.status === 401) {
    state.me = null;
    renderAccount();
    route();
    throw new AuthError("請先登入。");
  }
  if (!res.ok) {
    const body = await res.json().catch(() => ({}));
    throw new Error(body.error || `請求失敗（HTTP ${res.status}）`);
  }
  return res.status === 204 ? null : res.json();
}

/** In-page replacement for window.confirm(). Resolves true when confirmed. */
function confirmDialog({ title, message, confirmText = "確認", danger = false }) {
  return new Promise((resolve) => {
    const cancel = h("button", { class: "btn btn-secondary", type: "submit", value: "cancel", autofocus: true }, "取消");
    const ok = h("button", { class: "btn" + (danger ? " btn-danger" : ""), type: "submit", value: "ok" }, confirmText);
    const dialog = h("dialog", { class: "modal", "aria-labelledby": "modal-title", "aria-describedby": "modal-text" },
      h("form", { method: "dialog" },
        h("div", { class: "modal-body" },
          h("div", { class: "modal-icon" + (danger ? " danger" : ""), "aria-hidden": "true" }, icon(danger ? "trash" : "open")),
          h("div", {},
            h("h2", { id: "modal-title" }, title),
            h("p", { id: "modal-text" }, message))),
        h("div", { class: "modal-foot" }, cancel, ok)));
    // Clicking the dimmed backdrop (the dialog element itself) cancels.
    dialog.addEventListener("click", (e) => { if (e.target === dialog) dialog.close("cancel"); });
    dialog.addEventListener("close", () => {
      resolve(dialog.returnValue === "ok");
      dialog.remove();
    });
    document.body.append(dialog);
    dialog.showModal();
  });
}

let toastTimer;
function toast(text) {
  const el = document.getElementById("toast");
  el.textContent = text;
  el.classList.add("show");
  clearTimeout(toastTimer);
  toastTimer = setTimeout(() => el.classList.remove("show"), 2400);
}

const CUSTOM_EMOJI = /^<(a?):([\w~]+):(\d+)>$/;

/** "🎮" or "<:name:id>" → node */
function emojiNode(value) {
  const m = CUSTOM_EMOJI.exec((value || "").trim());
  if (m) {
    return h("img", {
      src: `https://cdn.discordapp.com/emojis/${m[3]}.${m[1] ? "gif" : "png"}?size=48`,
      alt: `:${m[2]}:`,
    });
  }
  return h("span", { class: "glyph" }, value);
}

/** Split into rows of `n`, the way Discord lays out buttons. */
function rowsOf(list, n) {
  const rows = [];
  for (let i = 0; i < list.length; i += n) rows.push(list.slice(i, i + n));
  return rows;
}

function initials(name) {
  return name.split(/\s+/).map((w) => [...w][0] || "").join("").slice(0, 2);
}

function guildAvatar(g) {
  return h("div", { class: "avatar", "aria-hidden": "true" },
    g.icon_url ? h("img", { src: g.icon_url, alt: "" }) : initials(g.name));
}

function chip(name, color, extraClass) {
  return h("span", { class: "chip" + (extraClass ? " " + extraClass : ""), style: { "--role": color || "var(--faint)" } },
    h("span", { class: "dot" }), name);
}

function notice(kind, text) {
  return h("div", { class: `notice ${kind}`, role: kind === "error" ? "alert" : null },
    h("span", { class: "dot" }), h("div", {}, text));
}

const formatDate = (iso) =>
  new Date(iso).toLocaleString("zh-TW", {
    year: "numeric", month: "2-digit", day: "2-digit",
    hour: "2-digit", minute: "2-digit", hour12: false,
  });

function mount(...nodes) {
  document.getElementById("app").replaceChildren(...nodes);
}

/** Coloured band with the page title, then the content overlapping its edge. */
function layout(head, ...content) {
  return [
    h("div", { class: "band" },
      h("div", { class: "container" + (head.wide ? " wide" : "") },
        head.crumb && h("a", { class: "crumb", href: "#/" }, icon("back"), head.crumb),
        h("div", { class: "title-row" },
          h("div", {}, head.avatar, h("h1", {}, head.title)),
          head.action),
        head.subtitle && h("p", { class: "subtitle" }, head.subtitle))),
    h("div", { class: "container page" + (head.wide ? " wide" : "") }, content),
  ];
}

const loadingPanel = (text) => h("div", { class: "panel" }, h("p", { class: "empty" }, text));

// -------------------------------------------------------------------- state

const state = {
  me: undefined, // undefined: unknown · null: signed out
  guilds: null,
};

// ------------------------------------------------------------------ account

function renderAccount() {
  const slot = document.getElementById("user-slot");
  if (!state.me) return slot.replaceChildren();
  slot.replaceChildren(
    h("img", { src: state.me.avatar_url, alt: "" }),
    h("span", { class: "name" }, state.me.name),
    h("form", { method: "post", action: "/auth/logout" },
      h("button", { class: "btn btn-on-dark btn-sm", type: "submit" }, "登出")),
  );
}

// ------------------------------------------------------------------ landing

function viewLanding() {
  const failed = new URLSearchParams(location.search).get("login") === "failed";

  const demo = [
    { role: "遊戲夜", color: "#3e7bd6" },
    { role: "繪圖同好", color: "#c4457c" },
    { role: "公告通知", color: "#2c9a63" },
  ];
  const held = new Set(["遊戲夜"]);
  const buttons = h("div", { class: "dbtns" });
  const chips = h("div", { class: "chips" });

  function paint(changed) {
    buttons.replaceChildren(h("div", { class: "dbtn-row" }, demo.map((d) =>
      h("button", {
        class: "dbtn", type: "button",
        "aria-pressed": String(held.has(d.role)),
        onclick: () => {
          held.has(d.role) ? held.delete(d.role) : held.add(d.role);
          paint(d.role);
        },
      }, d.role))));

    const mine = demo.filter((d) => held.has(d.role));
    chips.replaceChildren(...(mine.length
      ? mine.map((d) => chip(d.role, d.color, d.role === changed ? "enter" : ""))
      : [h("span", { class: "placeholder" }, "沒有身分組")]));
  }
  paint();

  mount(h("div", { class: "landing-wrap" },
    h("div", { class: "container landing" },
      h("section", {},
        h("h1", {}, "按一下按鈕，", h("br"), "拿一個身分組。"),
        h("p", { class: "lede" },
          "在 Discord 頻道發一則訊息，替每個表情配一個身分組。成員按下按鈕就會得到身分組，再按一次可以移除；回覆只有本人看得到。"),
        failed && notice("error", "登入沒有完成。請再試一次，並在 Discord 的授權頁面按「授權」。"),
        h("div", { class: "cta" },
          h("a", { class: "btn btn-light btn-lg", href: "/auth/login" }, "使用 Discord 登入")),
        h("p", { class: "fineprint" }, "只會讀取你的使用者名稱與伺服器清單。"),
      ),
      h("section", { class: "panel", "aria-label": "互動示範：點擊按鈕" },
        h("div", { class: "panel-body preview" },
          h("div", { class: "message" },
            h("div", { class: "bot-avatar", "aria-hidden": "true" }, "R"),
            h("div", {},
              h("div", { class: "message-meta" }, h("strong", {}, "Rolebot"), h("span", { class: "tag" }, "應用程式")),
              h("div", { class: "embed", style: { borderLeftColor: demo[0].color } },
                h("h3", {}, "選擇你的興趣"),
                h("div", { class: "legend" },
                  demo.map((d) => h("div", { class: "legend-line" },
                    h("span", { class: "mention", style: { color: d.color, background: d.color + "14" } }, "@" + d.role)))),
              ),
              buttons,
            ),
          ),
        ),
        h("div", { class: "member-row" }, h("span", { class: "who" }, "你的身分組"), chips),
      ),
    ),
  ));
}

// -------------------------------------------------------------- server list

// refresh: also re-ask Discord for the user's servers (rate-limited; on demand only)
// reload:  re-fetch from our API, which always re-checks where the bot is
async function viewGuildList({ refresh = false, reload = false } = {}) {
  if (!state.guilds || refresh || reload) {
    if (!state.guilds) mount(...layout({ title: "伺服器", subtitle: "你擁有管理權限的伺服器。邀請機器人後回到這個分頁，狀態會自動更新。" }, loadingPanel("正在讀取伺服器…")));
    try {
      state.guilds = await api("/guilds" + (refresh ? "?refresh=true" : ""));
    } catch (err) {
      if (!(err instanceof AuthError)) mount(...layout({ title: "伺服器", subtitle: "你擁有管理權限的伺服器。邀請機器人後回到這個分頁，狀態會自動更新。" }, notice("error", err.message)));
      return;
    }
  }
  if (currentRoute().name !== "list") return;

  const joined = state.guilds.filter((g) => g.bot_present).length;

  const row = (g) =>
    h("li", { class: "guild-row" },
      guildAvatar(g),
      h("div", { class: "name", title: g.name }, g.name),
      h("div", { class: "status" + (g.bot_present ? " on" : "") },
        h("span", { class: "dot" }), g.bot_present ? "已加入" : "未加入"),
      g.bot_present
        ? h("a", { class: "btn btn-sm", href: `#/g/${g.id}` }, "管理")
        : h("a", { class: "btn btn-secondary btn-sm", href: g.invite_url, target: "_blank", rel: "noopener" }, "邀請機器人"),
    );

  const refreshBtn = h("button", {
    class: "btn btn-on-dark", type: "button",
    onclick: async () => {
      refreshBtn.disabled = true;
      await viewGuildList({ refresh: true });
      toast("已更新伺服器清單");
    },
  }, icon("refresh"), "重新整理");

  mount(...layout({ ...{ title: "伺服器", subtitle: "你擁有管理權限的伺服器。邀請機器人後回到這個分頁，狀態會自動更新。" }, action: refreshBtn },
    h("section", { class: "panel" },
      h("div", { class: "panel-head" },
        h("h2", {}, "全部", h("span", { class: "count" }, `${joined} / ${state.guilds.length} 已加入`))),
      state.guilds.length
        ? h("ul", { class: "rows" }, state.guilds.map(row))
        : h("p", { class: "empty" }, "沒有找到你能管理的伺服器。需要「管理伺服器」或「管理員」權限才會列在這裡。"),
    ),
  ));
}

// ---------------------------------------------------------------- workbench

const SWATCHES = ["#6344d4", "#3e7bd6", "#2c9a63", "#c4457c", "#d08a1a", "#1a1726"];
const MAX_ENTRIES = 20;

async function viewGuild(guildId) {
  const cached = state.guilds?.find((g) => g.id === guildId);
  const head = { crumb: "伺服器", title: cached?.name || "伺服器", avatar: cached && guildAvatar(cached), wide: true };
  mount(...layout(head, loadingPanel("正在讀取伺服器資料…")));

  let guild, panels;
  try {
    [guild, panels] = await Promise.all([
      api(`/guilds/${guildId}`),
      api(`/guilds/${guildId}/panels`),
    ]);
  } catch (err) {
    if (!(err instanceof AuthError)) {
      mount(...layout(head, notice("error", err.message)));
    }
    return;
  }
  if (currentRoute().guildId !== guildId) return;

  const roleById = new Map(guild.roles.map((r) => [r.id, r]));
  const channelById = new Map(guild.channels.map((c) => [c.id, c]));

  const blank = () => ({ emoji: "", label: "", role_id: "", labelEdited: false });
  const draft = {
    channel_id: guild.channels[0]?.id || "",
    title: "",
    description: "",
    color: SWATCHES[0],
    entries: [blank()],
  };
  let lit = -1;

  // ------------------------------------------------------------ fields

  const channelSelect = h("select", {
    class: "select", id: "f-channel",
    onchange: (e) => { draft.channel_id = e.target.value; syncSubmit(); },
  });
  const byCategory = new Map();
  for (const c of guild.channels) {
    const key = c.category || "";
    if (!byCategory.has(key)) byCategory.set(key, []);
    byCategory.get(key).push(c);
  }
  for (const [cat, list] of byCategory) {
    const opts = list.map((c) => h("option", { value: c.id }, "# " + c.name));
    channelSelect.append(...(cat ? [h("optgroup", { label: cat }, opts)] : opts));
  }

  const titleInput = h("input", {
    class: "input", id: "f-title", type: "text", maxlength: 256, placeholder: "選擇你的身分組",
    oninput: (e) => { draft.title = e.target.value; paintPreview(); syncSubmit(); },
  });

  const descInput = h("textarea", {
    class: "input", id: "f-desc", maxlength: 3500,
    placeholder: "說明這則訊息的用途。表情與身分組的對照會自動列在最後。",
    oninput: (e) => { draft.description = e.target.value; paintPreview(); },
  });

  const swatches = h("div", { class: "swatches", role: "group", "aria-label": "邊條顏色" });
  function paintSwatches() {
    const isCustom = draft.color && !SWATCHES.includes(draft.color);
    swatches.replaceChildren(
      ...SWATCHES.map((c) => h("button", {
        type: "button", class: "swatch", style: { background: c },
        "aria-label": c, "aria-pressed": String(draft.color === c),
        onclick: () => { draft.color = c; paintSwatches(); paintPreview(); },
      })),
      h("span", { class: "swatch-sep", "aria-hidden": "true" }),
      h("label", {
        class: "swatch swatch-custom" + (isCustom ? " selected" : ""),
        style: isCustom ? { background: draft.color } : {},
      },
        h("input", {
          type: "color", value: isCustom ? draft.color : "#5b6472", "aria-label": "自訂顏色",
          oninput: (e) => { draft.color = e.target.value; paintPreview(); },
          onchange: () => paintSwatches(),
        })),
      h("button", {
        type: "button", class: "swatch swatch-none", "aria-label": "不使用顏色",
        "aria-pressed": String(draft.color == null),
        onclick: () => { draft.color = null; paintSwatches(); paintPreview(); },
      }),
    );
  }

  // ------------------------------------------------------------ mapping

  const mapRows = h("div", { class: "map" });
  const mapCount = h("span");
  const addBtn = h("button", {
    type: "button", class: "btn btn-quiet btn-sm accent",
    onclick: () => {
      draft.entries.push(blank());
      paintMapping();
      mapRows.querySelectorAll(".emoji-slot .input")[draft.entries.length - 1]?.focus();
    },
  }, icon("plus"), "新增一組");

  let picker = null;
  const closePicker = () => { picker?.remove(); picker = null; };
  const onDocClick = (e) => { if (picker && !e.target.closest(".emoji-slot")) closePicker(); };
  const onKey = (e) => { if (e.key === "Escape") closePicker(); };
  document.addEventListener("click", onDocClick);
  document.addEventListener("keydown", onKey);
  cleanup = () => {
    document.removeEventListener("click", onDocClick);
    document.removeEventListener("keydown", onKey);
  };

  function setLit(i) {
    lit = i;
    mapRows.querySelectorAll(".map-row").forEach((el, j) => el.classList.toggle("lit", j === i));
    previewBody.querySelectorAll("[data-i]").forEach((el) => el.classList.toggle("lit", Number(el.dataset.i) === i));
  }

  function emojiSlot(entry, i) {
    const slot = h("div", { class: "emoji-slot" });
    const input = h("input", {
      class: "input", type: "text", value: entry.emoji, placeholder: "表情",
      "aria-label": `第 ${i + 1} 組表情`,
      oninput: (e) => { entry.emoji = e.target.value.trim(); paintCustom(); paintPreview(); syncSubmit(); },
    });
    const custom = h("span", { class: "emoji-custom", "aria-hidden": "true" });
    function paintCustom() {
      const isCustom = CUSTOM_EMOJI.test(entry.emoji);
      custom.hidden = !isCustom;
      custom.replaceChildren(isCustom ? emojiNode(entry.emoji) : "");
    }
    paintCustom();

    const trigger = h("button", {
      type: "button", class: "emoji-trigger", "aria-label": "選擇伺服器表情", "aria-haspopup": "dialog",
      onclick: (e) => {
        e.stopPropagation();
        const wasMine = picker?.parentElement === slot;
        closePicker();
        if (wasMine) return;
        picker = h("div", { class: "picker", role: "dialog", "aria-label": "伺服器表情" },
          guild.emojis.length
            ? [
                h("div", { class: "picker-title" }, "伺服器表情"),
                h("div", { class: "picker-grid" },
                  guild.emojis.map((em) => h("button", {
                    type: "button", title: em.name, "aria-label": em.name,
                    onclick: () => {
                      entry.emoji = em.value;
                      input.value = em.value;
                      paintCustom(); closePicker(); paintPreview(); syncSubmit();
                      input.focus();
                    },
                  }, h("img", { src: em.url, alt: "" })))),
              ]
            : h("p", {}, "這個伺服器沒有自訂表情。直接在欄位裡輸入或貼上表情即可。"),
        );
        slot.append(picker);
      },
    }, icon("smile"));

    slot.append(input, custom, trigger);
    return slot;
  }

  function labelInput(entry, i) {
    return h("input", {
      class: "input", type: "text", value: entry.label, maxlength: 80, placeholder: "按鈕名稱",
      "aria-label": `第 ${i + 1} 組按鈕名稱`,
      oninput: (e) => { entry.label = e.target.value; entry.labelEdited = true; paintPreview(); },
    });
  }

  function roleSelect(entry, i, label) {
    const dot = h("span", { class: "dot", style: { background: roleById.get(entry.role_id)?.color || "var(--line-strong)" } });
    const select = h("select", {
      class: "select", "aria-label": `第 ${i + 1} 組身分組`,
      onchange: (e) => {
        entry.role_id = e.target.value;
        // Until the name is edited by hand, it follows the chosen role.
        if (!entry.labelEdited) {
          entry.label = roleById.get(entry.role_id)?.name || "";
          label.value = entry.label;
        }
        dot.style.background = roleById.get(entry.role_id)?.color || "var(--line-strong)";
        paintPreview(); syncSubmit();
      },
    },
      h("option", { value: "" }, "選擇身分組"),
      guild.roles.map((r) => h("option", {
        value: r.id, disabled: !r.assignable, selected: r.id === entry.role_id,
      }, r.assignable ? r.name : `${r.name}（${r.reason}）`)),
    );
    return h("div", { class: "role-select" }, dot, select);
  }

  function paintMapping() {
    closePicker();
    mapRows.replaceChildren(
      h("div", { class: "map-head", "aria-hidden": "true" }, h("span", {}, "表情"), h("span", {}, "按鈕名稱"), h("span", {}, "身分組"), h("span")),
      ...draft.entries.map((entry, i) => {
        const label = labelInput(entry, i);
        return h("div", {
          class: "map-row" + (i === lit ? " lit" : ""),
          onmouseenter: () => setLit(i),
          onmouseleave: () => setLit(-1),
          onfocusin: () => setLit(i),
        },
          emojiSlot(entry, i),
          label,
          roleSelect(entry, i, label),
          h("button", {
            type: "button", class: "btn btn-quiet btn-square", "aria-label": `移除第 ${i + 1} 組`,
            disabled: draft.entries.length === 1,
            onclick: () => {
              draft.entries.splice(i, 1);
              lit = -1;
              paintMapping(); paintPreview(); syncSubmit();
            },
          }, icon("close")),
        );
      }),
    );
    mapCount.textContent = `${draft.entries.length} / ${MAX_ENTRIES}`;
    addBtn.disabled = draft.entries.length >= MAX_ENTRIES;
  }

  // ------------------------------------------------------------ preview

  const previewBody = h("div", { class: "panel-body preview" });

  function mention(roleId) {
    const r = roleById.get(roleId);
    if (!r) return h("span", { class: "placeholder" }, "未選擇身分組");
    const color = r.color || "#444955";
    return h("span", { class: "mention", style: { color, background: color + "14" } }, "@" + r.name);
  }

  function paintPreview() {
    const filled = draft.entries.map((e, i) => ({ ...e, i })).filter((e) => e.emoji);
    const hover = (i) => ({ onmouseenter: () => setLit(i), onmouseleave: () => setLit(-1) });

    previewBody.replaceChildren(
      h("div", { class: "message" },
        h("div", { class: "bot-avatar", "aria-hidden": "true" }, "R"),
        h("div", { style: { minWidth: 0 } },
          h("div", { class: "message-meta" }, h("strong", {}, "Rolebot"), h("span", { class: "tag" }, "應用程式")),
          h("div", { class: "embed", style: { borderLeftColor: draft.color || "var(--line-strong)" } },
            h("h3", {}, draft.title.trim() || h("span", { class: "placeholder" }, "標題")),
            draft.description.trim() && h("div", { class: "body" }, draft.description.trim()),
            filled.length > 0 && h("div", { class: "legend" },
              filled.map((e) => h("div", {
                class: "legend-line" + (e.i === lit ? " lit" : ""), "data-i": e.i, ...hover(e.i),
              }, emojiNode(e.emoji), mention(e.role_id)))),
          ),
          filled.length > 0 && h("div", { class: "dbtns" },
            rowsOf(filled, 5).map((row) => h("div", { class: "dbtn-row" },
              row.map((e) => h("span", {
                class: "dbtn" + (e.i === lit ? " lit" : ""), "data-i": e.i, ...hover(e.i),
              }, emojiNode(e.emoji), e.label.trim() && h("span", {}, e.label.trim())))))),
        ),
      ),
    );
  }

  // ------------------------------------------------------------ submit

  const errorEl = h("p", { class: "form-error", role: "alert" });
  const submitBtn = h("button", { class: "btn", type: "submit" });

  function syncSubmit() {
    const channel = channelById.get(draft.channel_id);
    submitBtn.textContent = channel ? `發送到 #${channel.name}` : "發送";
    submitBtn.disabled = !(
      channel && draft.title.trim() &&
      draft.entries.every((e) => e.emoji && e.role_id)
    );
  }

  async function submit(e) {
    e.preventDefault();
    if (submitBtn.disabled) return;
    errorEl.textContent = "";
    submitBtn.disabled = true;
    submitBtn.textContent = "發送中…";
    try {
      const panel = await api(`/guilds/${guildId}/panels`, {
        method: "POST",
        body: JSON.stringify({
          channel_id: draft.channel_id,
          title: draft.title,
          description: draft.description,
          color: draft.color,
          entries: draft.entries.map(({ emoji, label, role_id }) => ({ emoji, label, role_id })),
        }),
      });
      panels.unshift(panel);
      paintSent();
      Object.assign(draft, { title: "", description: "", entries: [blank()] });
      titleInput.value = "";
      descInput.value = "";
      lit = -1;
      paintMapping(); paintPreview();
      toast(`已發送到 #${channelById.get(panel.channel_id)?.name || "頻道"}`);
    } catch (err) {
      if (!(err instanceof AuthError)) errorEl.textContent = err.message;
    } finally {
      syncSubmit();
    }
  }

  // ------------------------------------------------------------ sent list

  const sentCount = h("span", { class: "count" });
  const sentBody = h("div");

  function paintSent() {
    sentCount.textContent = String(panels.length);
    if (!panels.length) {
      sentBody.replaceChildren(h("p", { class: "empty" }, "還沒有發送過訊息。"));
      return;
    }
    sentBody.replaceChildren(
      h("ul", { class: "rows" },
        panels.map((p) => h("li", { class: "sent-item" },
          h("div", { class: "sent-top" },
            h("span", { class: "dot", style: { background: p.color || "var(--line-strong)" } }),
            h("strong", { title: p.title }, p.title)),
          h("div", { class: "sent-meta" },
            "#" + (channelById.get(p.channel_id)?.name || "未知頻道"), " · ", formatDate(p.created_at)),
          h("div", { class: "cell-pairs" },
            p.entries.map((e) => {
              const r = roleById.get(e.role_id);
              return h("span", { class: "pair" }, emojiNode(e.emoji), e.label && h("span", { class: "pair-label" }, e.label), chip(r?.name || "已刪除的身分組", r?.color));
            })),
          h("div", { class: "cell-actions" },
            h("a", { class: "btn btn-quiet btn-sm accent", href: p.jump_url, target: "_blank", rel: "noopener" }, icon("open"), "開啟"),
            h("button", {
              class: "btn btn-quiet btn-sm danger", type: "button",
              onclick: async (ev) => {
                const confirmed = await confirmDialog({
                  title: `刪除「${p.title}」？`,
                  message: "Discord 上的訊息會一起刪除，成員已經拿到的身分組會保留。",
                  confirmText: "刪除",
                  danger: true,
                });
                if (!confirmed) return;
                const btn = ev.currentTarget;
                btn.disabled = true;
                try {
                  await api(`/guilds/${guildId}/panels/${p.id}`, { method: "DELETE" });
                  panels = panels.filter((x) => x.id !== p.id);
                  paintSent();
                  toast("已刪除");
                } catch (err) {
                  btn.disabled = false;
                  if (!(err instanceof AuthError)) toast(err.message);
                }
              },
            }, "刪除"),
          ),
        ))),
    );
  }

  // ------------------------------------------------------------ layout

  paintSwatches();
  paintMapping();
  paintPreview();
  paintSent();
  syncSubmit();

  const warnings = [
    !guild.bot_can_manage_roles &&
      notice("warn", "機器人沒有「管理身分組」權限，成員按了按鈕也拿不到身分組。請在伺服器設定裡替機器人加上這個權限。"),
    guild.bot_can_manage_roles && guild.roles.length > 0 && guild.roles.every((r) => !r.assignable) &&
      notice("warn", "目前沒有可以發放的身分組。請在伺服器設定把機器人的身分組拖到要發放的身分組上方。"),
    guild.channels.length === 0 &&
      notice("warn", "機器人看不到任何文字頻道。請確認它有「檢視頻道」權限。"),
  ];

  const field = (label, control, hint, forId) =>
    h("div", { class: "field" },
      h(forId ? "label" : "div", { class: "label", for: forId }, h("span", {}, label), hint && h("span", { class: "hint" }, hint)),
      control);

  mount(...layout({ crumb: "伺服器", title: guild.name, avatar: guildAvatar(guild), wide: true },
    warnings,
    h("div", { class: "workbench" },
      h("form", { class: "panel form-panel", onsubmit: submit, novalidate: true },
        h("div", { class: "panel-head" }, h("h2", {}, "新增身分組訊息")),
        h("div", { class: "panel-body fields" },
          field("頻道", channelSelect, null, "f-channel"),
          field("標題", titleInput, null, "f-title"),
          field("內文", descInput, "選填", "f-desc"),
          field("邊條顏色", swatches),
          field("表情與身分組", h("div", {}, mapRows, h("div", { class: "map-foot" }, addBtn, mapCount))),
        ),
        h("div", { class: "panel-foot" }, errorEl, submitBtn),
      ),
      h("aside", { class: "panel preview-panel", "aria-label": "訊息預覽" },
        h("div", { class: "panel-head" }, h("h2", {}, "預覽")),
        previewBody,
        h("p", { class: "panel-note" }, "成員按下按鈕會得到對應的身分組，已擁有時可以選擇移除；回覆只有本人看得到。"),
      ),
      h("section", { class: "panel sent" },
        h("div", { class: "panel-head" }, h("h2", {}, "已發送的訊息", sentCount)),
        sentBody,
      ),
    ),
  ));
}

// ------------------------------------------------------------------- router

let cleanup = null;

function currentRoute() {
  const m = /^#\/g\/(\d+)/.exec(location.hash);
  return m ? { name: "guild", guildId: m[1] } : { name: "list" };
}

function route() {
  cleanup?.();
  cleanup = null;
  if (state.me === null) return viewLanding();
  const r = currentRoute();
  document.querySelector(".topbar .container")?.classList.toggle("wide", r.name === "guild");
  if (r.name === "guild") viewGuild(r.guildId);
  else viewGuildList();
  document.getElementById("app").focus({ preventScroll: true });
  window.scrollTo(0, 0);
}

window.addEventListener("hashchange", route);

// Back from the invite tab: quietly re-check which servers have the bot.
document.addEventListener("visibilitychange", () => {
  if (document.visibilityState === "visible" && state.me && currentRoute().name === "list" && state.guilds) {
    viewGuildList({ reload: true });
  }
});

(async function boot() {
  try {
    state.me = await api("/me");
  } catch {
    state.me = null;
  }
  renderAccount();
  route();
})();
