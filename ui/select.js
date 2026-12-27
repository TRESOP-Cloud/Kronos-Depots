"use strict";
(() => {
  let pop = null, sel = null, items = [], hi = -1;
  const close = () => { if (pop) pop.remove(); pop = sel = null; items = []; hi = -1; };
  const mark = (i) => { hi = i; items.forEach((e, k) => e.classList.toggle("hi", k === i)); if (items[i]) items[i].scrollIntoView({ block: "nearest" }); };
  const pick = (i) => {
    const s = sel;
    close();
    if (s.selectedIndex !== i && i >= 0) { s.selectedIndex = i; s.dispatchEvent(new Event("change", { bubbles: true })); }
    s.focus();
  };
  const open = (s) => {
    close();
    sel = s;
    pop = document.createElement("div");
    pop.className = "pop";
    pop.dir = "ltr";
    pop.setAttribute("role", "listbox");
    items = [...s.options].map((o, i) => {
      const e = document.createElement("div");
      e.textContent = o.textContent;
      e.setAttribute("role", "option");
      e.classList.toggle("on", i === s.selectedIndex);
      e.onmousedown = (ev) => { ev.preventDefault(); ev.stopPropagation(); pick(i); };
      e.onmousemove = () => hi !== i && mark(i);
      pop.append(e);
      return e;
    });
    document.body.append(pop);
    const r = s.getBoundingClientRect();
    pop.style.minWidth = r.width + "px";
    pop.style.top = r.bottom + 4 + "px";
    pop.style.left = Math.max(4, Math.min(r.left, innerWidth - pop.offsetWidth - 4)) + "px";
    mark(s.selectedIndex);
  };
  document.addEventListener("mousedown", (e) => {
    if (pop && pop.contains(e.target)) return;
    const s = e.target.closest && e.target.closest("select");
    if (!s || s.disabled || e.button) return close();
    e.preventDefault();
    if (sel === s) return close();
    s.focus();
    open(s);
  }, true);
  document.addEventListener("keydown", (e) => {
    if (pop) {
      if (e.key === "ArrowDown") mark((hi + 1) % items.length);
      else if (e.key === "ArrowUp") mark((hi + items.length - 1) % items.length);
      else if (e.key === "Enter" || e.key === " ") pick(hi);
      else if (e.key === "Escape") close();
      else if (e.key !== "Tab") return;
      else return close();
      e.preventDefault();
    } else if (e.target.tagName === "SELECT" && ["Enter", " ", "ArrowDown", "ArrowUp", "F4"].includes(e.key)) {
      e.preventDefault();
      open(e.target);
    }
  }, true);
  addEventListener("resize", close);
  addEventListener("blur", close);
  document.addEventListener("scroll", (e) => { if (pop && !pop.contains(e.target)) close(); }, true);
})();
