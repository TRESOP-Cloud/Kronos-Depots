"use strict";
const T = window.__TAURI__;
const call = (cmd, args) => T.core.invoke(cmd, args || {});
const $ = (s) => document.querySelector(s);
const $$ = (s) => [...document.querySelectorAll(s)];
const el = (tag, cls, text) => { const e = document.createElement(tag); if (cls) e.className = cls; if (text != null) e.textContent = text; return e; };

const LANGS = [
  ["en", "English", "en", "English", 1],
  ["es", "Español", "es", "Spanish", 2],
  ["fr", "Français", "fr", "French", 4],
  ["zh", "中文 (简体)", "zh-CN", "Chinese, Simplified", 6],
  ["pt", "Português (Brasil)", "pt-BR", "Portuguese, Brazil", 3],
  ["ru", "Русский", "ru", "Russian", 5],
  ["ar", "العربية", "ar", "Arabic", 7],
];
const WORDS = new Map(STRINGS.split("\n").map((l) => { const c = l.split("\t"); return [c[0], c]; }));
let lang = LANGS[0];
const t = (key, ...args) => {
  const c = WORDS.get(key);
  if (!c) return "";
  return (c[lang[4]] || c[1]).replace(/\{(\d)\}/g, (_, n) => args[n] ?? "");
};
const SHAPES = {
  eye: '<svg viewBox="0 0 24 24"><path d="M2.5 12S6 5.5 12 5.5 21.5 12 21.5 12 18 18.5 12 18.5 2.5 12 2.5 12z"/><circle cx="12" cy="12" r="2.8"/></svg>',
  max: '<svg viewBox="0 0 10 10"><rect x=".5" y=".5" width="9" height="9" rx="1"/></svg>',
  restore: '<svg viewBox="0 0 10 10"><rect x=".5" y="2.5" width="7" height="7" rx="1"/><path d="M2.5 2.5V1.5a1 1 0 0 1 1-1h5a1 1 0 0 1 1 1v5a1 1 0 0 1-1 1h-1"/></svg>',
};

let info = null;
let state = { running: false };
let picks = new Set();
let method = "phone";
let note = null;
let folded = false;
let firstTime = false;
let wait = null;
let fresh = "";
let sizing = 0;

const secondsLeft = () => (wait ? Math.max(0, Math.ceil((wait.until - Date.now()) / 1000)) : 0);
const held = () => !!wait && !state.running && (wait.resume || secondsLeft() > 0);
const locked = () => state.running || (!!wait && wait.resume);
const clock = (n) => [Math.floor(n / 3600), Math.floor(n / 60) % 60, n % 60].filter((x, i) => i || x).map((x, i) => (i ? String(x).padStart(2, "0") : x)).join(":");
const takeWait = (i) => { wait = i.wait && !i.state.running ? { until: Date.now() + i.wait.left * 1000, resume: i.wait.resume, picks: i.wait.picks } : null; };

const gb = (n) => {
  const [v, u] = n >= 1e9 ? [n / 1e9, "GB"] : n >= 1e6 ? [n / 1e6, "MB"] : [n / 1e3, "KB"];
  return `${v.toLocaleString(lang[2] === "ar" ? "en" : lang[2], { maximumFractionDigits: v < 100 ? 1 : 0 })} ${u}`;
};
const toGet = (n, sure) => t(sure ? "size_known" : "size_upto", iso(gb(n)));
const iso = (s) => `\u2068${s}\u2069`;
const failText = (f) => {
  if (!f || !f.code) return t("other_error", iso(String(f)));
  if (f.code === "no_space") return t(f.code, iso(gb(Number(f.args[0]))), iso(gb(Number(f.args[1]))));
  if (f.code === "depot_refused") return t(f.code, iso(f.args[0]), iso(t(f.args[1])));
  const key = f.code === "stopped" ? "stopped" : f.code;
  return WORDS.has(key) ? t(key, ...(f.args || []).map(iso)) : t("other_error", f.code);
};

function say(kind, make) { note = make ? { kind, make } : null; drawSay(); }
function drawSay() {
  const e = $("#say");
  e.hidden = !note;
  if (!note) return;
  e.className = "say " + note.kind;
  e.textContent = note.make();
}

let answerModal = null;
function ask(title, body, buttons) {
  if (answerModal) answerModal(false);
  return new Promise((res) => {
    const end = (v) => { $("#veil").hidden = true; answerModal = null; res(v); };
    answerModal = end;
    $("#m-title").textContent = title;
    $("#m-body").replaceChildren(...body);
    $("#m-btns").replaceChildren(...buttons.map(([label, value, cls]) => { const b = el("button", cls, label); b.onclick = () => end(value); return b; }));
    $("#veil").hidden = false;
    $("#m-btns").lastChild.focus();
  });
}
document.addEventListener("keydown", (e) => { if (e.key === "Escape" && answerModal && !firstTime) answerModal(false); });

function words() {
  document.documentElement.lang = lang[2];
  document.documentElement.dir = lang[0] === "ar" ? "rtl" : "ltr";
  $$("[data-t]").forEach((e) => { e.textContent = t(e.dataset.t); });
  $$("[data-hint]").forEach((e) => { e.placeholder = t(e.dataset.hint); });
  $("#min").title = t("minimize");
  $("#close").title = t("close");
  $("#lang").setAttribute("aria-label", t("display_language"));
}

const all = () => [...info.modes, ...info.langs];
const have = (id) => !!all().find((i) => i.id === id && i.installed);

function drawPicks() {
  $("#modes").replaceChildren(...info.modes.map((m) => {
    const box = el("div", "slot");
    const b = el("button", "tile" + (picks.has(m.id) ? " on" : ""));
    b.dataset.id = m.id;
    b.setAttribute("aria-pressed", picks.has(m.id));
    b.append(el("b", "", t(m.id)));
    if (m.installed) b.append(el("span", "have", t("installed")));
    else if (m.id === "wz") b.append(el("span", "need", t("carry")));
    b.disabled = locked();
    const eye = el("button", "ghost eye");
    eye.dataset.eye = m.id;
    eye.innerHTML = SHAPES.eye;
    eye.title = t("see_depots");
    eye.setAttribute("aria-label", `${t("see_depots")}: ${t(m.id)}`);
    box.append(b, eye);
    return box;
  }));
  $("#langs").replaceChildren(...info.langs.map((l) => {
    const b = el("button", "chip" + (picks.has(l.id) ? " on" : "") + (l.installed ? " have" : ""), t(l.id));
    b.dataset.id = l.id;
    b.setAttribute("aria-pressed", picks.has(l.id));
    if (l.installed) b.title = t("installed");
    b.disabled = locked();
    return b;
  }));
  const has = info.langs.filter((l) => l.installed).map((l) => l.id);
  const list = ["en", ...has];
  if (!list.includes(info.gameLang)) list.push(info.gameLang);
  $("#plays").hidden = list.length < 2;
  $("#game-lang").replaceChildren(...list.map((id) => { const o = el("option", "", id === "other" ? "force_language.txt" : t(id)); o.value = id; return o; }));
  $("#game-lang").value = info.gameLang;
  $("#game-lang").disabled = locked();
  $("#count").textContent = t("n_installed", info.modes.filter((m) => m.installed).length, info.modes.length);
  $$("#method button").forEach((b) => { b.classList.toggle("on", b.dataset.m === method); b.disabled = locked(); });
  $("#about").textContent = `${t("about_" + method)} ${t("about_email")}`;
}

function drawButtons() {
  const busy = state.running, user = $("#user").value.trim(), n = picks.size;
  const recheck = n > 0 && [...picks].every(have);
  const go = $("#go");
  go.textContent = recheck ? t("verify_n", n) : n ? t("install_n", n) : t("install");
  go.disabled = busy || held() || !user || !n;
  go.title = held() ? t("limited") : !user ? t("need_username") : !n ? t("nothing_picked") : "";
  $("#verify").hidden = !info.root || !all().some((i) => i.installed);
  $("#verify").disabled = busy || held() || !user;
  $("#verify").title = held() ? t("limited") : "";
  $("#stop").hidden = !busy;
  for (const id of ["#user", "#pass", "#change"]) $(id).disabled = locked();
  drawSize();
}

function drawWait() {
  $("#wait").hidden = !wait || state.running;
  if ($("#wait").hidden) return;
  $("#wait-text").textContent = held() ? `${t("wait_left", iso(clock(secondsLeft())))} ${t(wait.resume ? "wait_resume" : "wait_manual")}` : t("wait_over");
  $("#wait-off").hidden = !wait.resume;
}

async function drawSize() {
  const mine = ++sizing, e = $("#size");
  const n = !state.running && info.root && picks.size ? await call("size", { picks: [...picks] }).catch(() => null) : null;
  if (mine !== sizing) return;
  e.hidden = !n || !n[0];
  e.textContent = n ? toGet(...n) : "";
}

function drawTop() {
  $("#new").hidden = !fresh;
  $("#new-text").textContent = fresh ? t("new_version", iso(fresh)) : "";
  $("#top").textContent = state.running ? t(state.kind === "verify" ? "verifying" : "installing") : t(info.ready ? "top_yes" : "top_no");
  $("#no-exe").hidden = state.running || !info.noExe;
  $("#place").hidden = !info.root;
  $("#dir").textContent = info.dir;
  $("#older").hidden = !info.moveTo || state.running;
  $("#older-text").textContent = info.moveTo ? t("move_old", iso(info.moveTo)) : "";
  $("#move").disabled = locked();
}

function drawRun() {
  const s = state;
  $("#run").hidden = !(s.running || s.done || $("#out").childElementCount);
  $("#prog").hidden = !(s.running || s.done);
  const files = s.phase === "files", verify = s.kind === "verify";
  $("#step").textContent = !s.running ? (s.ok ? t(verify ? "end_verified" : "installed") : t("stopped"))
    : s.busy === "waiting" ? t("busy_waiting")
    : files ? t(verify ? "verifying_step" : "installing_step", t(s.item), s.step, s.steps)
    : t(s.phase === "sizes" ? "phase_sizes" : "phase_start");
  const much = [];
  if (s.running && files && s.busy !== "waiting") {
    if (s.busy === "check" && !verify) much.push(t("busy_check", iso(gb(s.checked)), iso(gb(s.to_check))));
    else if (s.total) much.push(t("size_of", iso(gb(s.got)), iso(gb(s.total))));
    if (s.busy === "download" && verify) much.push(t("busy_repair"));
    if (s.speed > 1e4) much.push(iso(`${gb(s.speed)}/s`));
    const min = Math.ceil(s.left / 60);
    if (s.left) much.push(min < 60 ? t("left_m", min) : t("left_h", Math.floor(min / 60), min % 60));
  } else if (s.running && s.fetch && s.busy !== "waiting") much.push(toGet(s.fetch, s.fetch_sure));
  $("#much").textContent = much.join(" · ");
  const checking = s.running && files && s.busy === "check" && !verify;
  $("#pct").textContent = (files && !checking) || s.ok ? `${(s.pct || 0).toFixed(1)}%` : "";
  $("#fill").style.width = `${s.pct || 0}%`;
  $(".track").classList.toggle("wait", !!s.running && (!files || checking) && !s.prompt);
  $(".track").classList.toggle("bad", !!s.done && !s.ok);
  const typed = ["password", "code", "email"].includes(s.prompt);
  const a = $("#answer"), was = a.hidden;
  $("#ask").hidden = !s.prompt;
  $("#ask").textContent = s.prompt ? (s.wrong_code ? t("wrong_code") + " " : "") + t("prompt_" + s.prompt) : "";
  a.hidden = !typed;
  a.type = s.prompt === "password" ? "password" : "text";
  a.placeholder = t(s.prompt === "password" ? "type_password" : "type_code");
  if (typed && was) { a.value = ""; a.focus(); a.scrollIntoView({ block: "center" }); }
}

function drawFold() {
  $("#out").hidden = folded;
  $("#fold").classList.toggle("shut", folded);
  $("#fold").title = t(folded ? "show_output" : "hide_output");
  $("#fold").setAttribute("aria-expanded", String(!folded));
}

function draw() {
  words();
  drawCopy();
  drawWait();
  $("#github").hidden = !info.repo;
  $("#credit").textContent = t("credit", info.tool);
  drawTop();
  drawPicks();
  drawButtons();
  drawRun();
  drawFold();
  drawSay();
  drawMax();
}

let copied = 0;
function drawCopy() {
  $("#copy").textContent = t(copied ? "copied" : "copy_report");
  $("#copy").title = t("copy_hint");
}
async function putOnClipboard(text) {
  try { await navigator.clipboard.writeText(text); } catch {
    const a = el("textarea");
    a.value = text;
    document.body.append(a);
    a.select();
    const ok = document.execCommand("copy");
    a.remove();
    if (!ok) throw new Error("clipboard");
  }
}

function line(text) {
  const o = $("#out"), low = o.scrollHeight - o.scrollTop - o.clientHeight < 40;
  const cls = /^Depot \d+ is (not available from|another region)/.test(text) ? "" : /error|fail|denied|unable|not available|rejected|incorrect/i.test(text) ? "err" : /^Depot \d+ - |^Total downloaded/.test(text) ? "ok" : "";
  o.append(el("div", cls, text));
  while (o.childElementCount > 1500) o.firstElementChild.remove();
  if (low) o.scrollTop = o.scrollHeight;
}

async function load(first) {
  info = await call("info");
  state = info.state;
  takeWait(info);
  if (first) {
    lang = LANGS.find((l) => l[0] === (info.lang || navigator.language.slice(0, 2).toLowerCase())) || LANGS[0];
    method = info.method === "code" ? "code" : "phone";
    $("#user").value = info.user;
    picks = new Set(wait && wait.resume ? wait.picks : info.picks.filter((id) => !have(id)));
    $("#lang").replaceChildren(...LANGS.map((l) => { const o = el("option", "", l[1] === l[3] ? l[1] : `${l[1]} (${l[3]})`); o.value = l[0]; return o; }));
    $("#lang").value = lang[0];
    info.lines.forEach(line);
  } else if (!state.running && state.ok) picks.clear();
}

async function recheck() {
  if (!info || state.running || answerModal) return;
  const seen = (i) => JSON.stringify([i.root, i.dir, i.moveTo, i.ready, i.noExe, i.modes, i.langs, i.gameLang, i.wait && [i.wait.resume, i.wait.left > 0]]);
  const now = await call("info");
  if (state.running || answerModal || now.state.running) return;
  takeWait(now);
  if (seen(now) === seen(info)) return;
  info = now;
  if (!info.root) {
    state = { running: false };
    $("#out").replaceChildren();
  }
  say();
  draw();
}

async function pickPlace() {
  const f = await call("pick_folder", { title: t("where") });
  if (!f) return false;
  await load();
  draw();
  return true;
}

async function start(ids, whole) {
  say();
  if (!info.root) {
    try { if (!(await pickPlace())) return; } catch (e) { return say("bad", () => failText(e)); }
    if (whole) ids = all().filter((i) => i.installed).map((i) => i.id);
  }
  const verify = ids.every(have), user = $("#user").value.trim();
  const names = all().filter((i) => ids.includes(i.id)).map((i) => t(i.id)).join(lang[0] === "ar" ? "، " : lang[0] === "zh" ? "、" : ", ");
  const body = [el("p", "", t(verify ? "ask_verify_text" : "ask_install_text", iso(names), iso(user))), el("code", "", info.moveTo || info.dir)];
  if (verify) body.push(el("p", "", t("ask_verify_kronos")));
  body.push(el("p", "", t(method === "code" ? "have_code" : "have_phone")));
  if (!(await ask(t(verify ? "ask_verify" : "ask_install"), body, [[t("cancel"), false, "ghost"], [t(verify ? "verify" : "install"), true, "primary"]]))) return;
  const password = $("#pass").value;
  $("#pass").value = "";
  $("#out").replaceChildren();
  try {
    await call("start", { picks: ids, user, method, password });
  } catch (e) { say("bad", () => failText(e)); }
}

async function ownership() {
  firstTime = true;
  await ask(t("own_title"), [el("p", "", t("own_store")), el("p", "", t("own_depots")), el("p", "", t("own_support"))], [[t("own_ok"), true, "primary"]]);
  firstTime = false;
  call("notice_read");
}

function depotRows(id) {
  return all().find((i) => i.id === id).depots.map(([depot, manifest, region]) => {
    const r = el("div", "pad-row");
    const b = el("button", "sm", "SteamDB");
    b.title = `steamdb.info/depot/${depot}`;
    b.setAttribute("aria-label", `SteamDB ${depot}`);
    b.onclick = () => call("open_depot", { depot });
    const where = el("span", "", manifest);
    if (region) where.append(" ", el("bdi", "muted", t("region_" + region)));
    r.append(el("span", "", depot), where, b);
    return r;
  });
}
function showDepots(mode) {
  const pad = el("div", "pad");
  const head = el("div", "pad-row pad-head");
  head.append(el("span", "", t("depot")), el("span", "", t("manifest")), el("span"));
  pad.append(el("b", "", t(mode)), head, ...depotRows(mode));
  for (const l of info.langs.filter((x) => picks.has(x.id))) pad.append(el("b", "", `${t("game_languages")}: ${t(l.id)}`), ...depotRows(l.id));
  pad.tabIndex = 0;
  const regional = info.modes.find((m) => m.id === mode).depots.some((d) => d[2]);
  ask(t("depots_of", t(mode)), regional ? [pad, el("p", "small", t("region_note"))] : [pad], [[t("close"), true, "primary"]]);
}

$("#modes").onclick = $("#langs").onclick = (e) => {
  const eye = e.target.closest("[data-eye]");
  if (eye) return showDepots(eye.dataset.eye);
  const b = e.target.closest("[data-id]");
  if (!b) return;
  const id = b.dataset.id, on = picks.has(id);
  if (info.langs.some((l) => l.id === id)) info.langs.forEach((l) => picks.delete(l.id));
  if (on) picks.delete(id); else picks.add(id);
  drawPicks();
  drawButtons();
  const same = $(`[data-id="${id}"]`);
  if (same) same.focus({ preventScroll: true });
};
$("#method").onclick = (e) => { const b = e.target.closest("[data-m]"); if (b) { method = b.dataset.m; drawPicks(); } };
$("#user").oninput = drawButtons;
$("#go").onclick = () => start([...picks]);
$("#verify").onclick = () => start(all().filter((i) => i.installed).map((i) => i.id), true);
$("#change").onclick = () => pickPlace().then((ok) => ok && say()).catch((e) => say("bad", () => failText(e)));
$("#move").onclick = async () => {
  say();
  $("#move").disabled = true;
  let bad = null;
  try { await call("move_old"); } catch (e) { bad = e; }
  await load();
  const { dir } = info;
  say(bad ? "bad" : "good", () => (bad ? failText(bad) : t("move_done", iso(dir))));
  draw();
};
$("#open").onclick = () => call("open_folder");
$("#licenses").onclick = () => call("open_licenses").catch((e) => say("bad", () => failText(e)));
$("#copy").onclick = async () => {
  try {
    await putOnClipboard(await call("copy_text"));
    clearTimeout(copied);
    copied = setTimeout(() => { copied = 0; drawCopy(); }, 2000);
    drawCopy();
  } catch (e) { say("bad", () => failText(e)); }
};
$("#wait-off").onclick = async () => {
  await call("stay_stopped");
  if (wait) wait.resume = false;
  draw();
};
$("#get-new").onclick = () => call("open_github", { release: true });
$("#github").onclick = () => call("open_github", { release: false });
$("#fold").onclick = () => { folded = !folded; drawFold(); };
$("#stop").onclick = async () => {
  if (await ask(t("ask_stop"), [el("p", "", t(state.kind === "verify" ? "ask_stop_verify" : "ask_stop_text"))], [[t("keep_going"), false, "ghost"], [t("stop"), true, "danger"]])) call("stop");
};
$("#answer").onkeydown = async (e) => {
  if (e.key !== "Enter" || !e.target.value) return;
  const text = e.target.value;
  e.target.value = "";
  try { await call("answer", { text }); } catch (x) { say("bad", () => failText(x)); }
};
$("#game-lang").onchange = async (e) => {
  const id = e.target.value;
  say();
  try { await call("set_game_lang", { id }); } catch (x) { say("bad", () => failText(x)); }
  info = await call("info");
  draw();
};
$("#lang").onchange = (e) => {
  lang = LANGS.find((l) => l[0] === e.target.value) || LANGS[0];
  call("set_lang", { lang: lang[0] });
  draw();
};

const win = T.window.getCurrentWindow();
async function drawMax() {
  const m = await win.isMaximized().catch(() => false);
  $("#max").innerHTML = m ? SHAPES.restore : SHAPES.max;
  $("#max").title = t(m ? "restore" : "maximize");
}
$("#min").onclick = () => win.minimize();
$("#max").onclick = () => win.toggleMaximize();
$("#close").onclick = () => win.close();
win.onResized(drawMax);
const focus = (on) => document.body.classList.toggle("focus", on);
addEventListener("focus", () => { focus(true); recheck().catch(() => {}); });
addEventListener("blur", () => focus(false));
document.addEventListener("contextmenu", (e) => { if (!e.target.closest("input, .out, .path, .say")) e.preventDefault(); });

T.event.listen("line", (e) => { line(String(e.payload)); if ($("#run").hidden) drawRun(); });
T.event.listen("state", async (e) => {
  const was = state.running;
  state = e.payload;
  if (state.running) wait = null;
  if (was !== state.running) {
    const s = state;
    if (s.running) setTimeout(() => $("#run").scrollIntoView({ block: "start", behavior: "smooth" }), 50);
    else {
      if (answerModal) answerModal(false);
      await load().catch(() => {});
      const { root, dir } = info, f = s.end;
      if (!(wait && f && f.code === "too_many_tries")) say(s.ok ? "good" : "bad", () => (f.code === "end_installed" ? t(f.code, iso(root), iso(dir)) : failText(f)));
      setTimeout(() => $("main").scrollTo({ top: 0, behavior: "smooth" }), 0);
      if (f && f.code === "bad_password") setTimeout(() => $("#pass").focus(), 0);
    }
    draw();
  } else drawRun();
});
T.event.listen("not-resumed", async (e) => {
  await load().catch(() => {});
  say("bad", () => failText(e.payload));
  draw();
});
let wasHeld = false;
setInterval(() => {
  if (!info || (!wait && !wasHeld)) return;
  drawWait();
  if (held() !== wasHeld) {
    wasHeld = held();
    drawPicks();
    drawButtons();
  }
}, 1000);

async function checkForNew() {
  if (!info.repo) return;
  try {
    const r = await fetch(`https://api.github.com/repos/${info.repo}/releases/latest`, { credentials: "omit", referrerPolicy: "no-referrer", cache: "no-store" });
    if (!r.ok) return;
    fresh = (await call("newer", { tag: String((await r.json()).tag_name) })) || "";
    if (fresh) drawTop();
  } catch { return; }
}

T.event.listen("ask-close", async () => {
  if (await ask(t("ask_close"), [el("p", "", t(state.kind === "verify" ? "ask_stop_verify" : "ask_stop_text"))], [[t("keep_going"), false, "ghost"], [t("stop_close"), true, "danger"]])) call("quit");
});

load(true).then(() => {
  focus(document.hasFocus());
  draw();
  if (!info.noticeRead) ownership();
  checkForNew();
}).catch((e) => { document.body.append(String(e)); }).finally(() => win.show());
