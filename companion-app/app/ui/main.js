"use strict";

// Rust sends the whole state as a `view`; this draws it. Before the PC is linked the window is the
// setup flow alone; afterwards a bar of tabs switches between Friends and Settings. Everything that
// came from outside is written with textContent, never as markup.
(function () {
  var tauri = window.__TAURI__;
  var SVG = "http://www.w3.org/2000/svg";
  var shown = null;

  function $(id) { return document.getElementById(id); }

  function add(parent, tag, className, text) {
    var node = document.createElement(tag);
    if (className) { node.className = className; }
    if (text) { node.textContent = text; }
    parent.appendChild(node);
    return node;
  }

  // An icon or illustration from the sprite in index.html.
  function symbol(parent, id, className) {
    var svg = document.createElementNS(SVG, "svg");
    svg.setAttribute("class", className);
    svg.setAttribute("aria-hidden", "true");
    var use = document.createElementNS(SVG, "use");
    use.setAttribute("href", "#" + id);
    svg.appendChild(use);
    parent.appendChild(svg);
    return svg;
  }

  function button(parent, label, quiet, iconId) {
    var b = add(parent, "button", quiet ? "button quiet" : "button", "");
    b.type = quiet ? "button" : "submit";
    if (iconId) { symbol(b, iconId, "icon"); }
    add(b, "span", "", label);
    return b;
  }

  function wait(parent, text) {
    var line = add(parent, "p", "wait", "");
    add(line, "span", "spinner", "");
    add(line, "span", "", text);
    return line;
  }

  function picture(parent, art, title, text) {
    var box = add(parent, "div", "state", "");
    symbol(box, art, "art");
    add(box, "h1", "", title);
    if (text) { add(box, "p", "", text); }
    return box;
  }

  // The same name always gets the same tint (FNV-1a over the UTF-16 units).
  function hue(name) {
    var h = 2166136261;
    for (var i = 0; i < name.length; i += 1) { h = Math.imul(h ^ name.charCodeAt(i), 16777619) >>> 0; }
    return "hue-" + (h % 8);
  }

  function person(list, row) {
    var li = add(list, "li", "row", "");
    var initial = (Array.from(row.name)[0] || "?").toUpperCase();
    var avatar = add(li, "span", "avatar " + hue(row.name) + (row.in_game ? " live" : ""), initial);
    avatar.setAttribute("aria-hidden", "true");
    var text = add(li, "span", "grow", "");
    add(text, "span", "title clip", row.name);
    if (row.in_game) {
      var said = "In game";
      if (row.character) { said += " · last on " + row.character; } // D8 revised 2026-12-06: delete this line to drop the character
      add(text, "span", "sub clip live", said);
    } else if (row.character) {
      add(text, "span", "sub clip", "Main: " + row.character);
    }
  }

  function group(parent, title, rows, count) {
    var label = add(parent, "h2", "label", title);
    if (count) { add(label, "span", "count", String(count)); }
    var list = add(parent, "ul", "card", "");
    rows.forEach(function (row) { person(list, row); });
  }

  function loading(panel) {
    wait(panel, "Getting the list from the site…");
    var card = add(panel, "div", "card", "");
    card.setAttribute("aria-hidden", "true");
    for (var i = 0; i < 3; i += 1) {
      var row = add(card, "div", "row", "");
      add(row, "span", "avatar skeleton", "");
      var text = add(row, "span", "grow", "");
      add(text, "span", "skeleton", "");
      add(text, "span", "skeleton short", "");
    }
  }

  function friends(view) {
    var panel = $("friends");
    panel.textContent = "";
    if (view.state === "starting") { return loading(panel); }
    if (view.state === "elsewhere") {
      return picture(panel, "art-rings", "Already running",
        "The companion already runs in the background on this PC. This window will take over when it stops.");
    }
    if (!view.rows.length) {
      return picture(panel, "art-quiet", "Nobody here yet",
        "When your friends link their PCs to the site, they appear here.");
    }
    var here = view.rows.filter(function (r) { return r.in_game; });
    var rest = view.rows.filter(function (r) { return !r.in_game; });
    if (here.length) { group(panel, "In game", here, here.length); }
    if (view.count === 0) { add(panel, "p", "lead", "Nobody is in game right now."); }
    group(panel, here.length ? "Everyone else" : "Everyone", rest, 0);
  }

  function field(parent, id, label, value, hint) {
    var wrap = add(parent, "div", "field", "");
    add(wrap, "label", "field-name", label).htmlFor = id;
    var line = add(wrap, "div", "inline", "");
    var input = add(line, "input", "", "");
    input.id = id;
    input.type = "text";
    input.value = value || "";
    input.spellcheck = false;
    input.autocomplete = "off";
    if (hint) { add(wrap, "small", "", hint); }
    return input;
  }

  function form(panel, view) {
    var alert = null;
    picture(panel, "art-rings", "Welcome to Forever Friends",
      "Link this PC to your group’s site once, and you will see who is in game.");
    if (view.note) {
      alert = add(panel, "div", "alert", "");
      alert.setAttribute("role", "alert");
      alert.tabIndex = -1;
      symbol(alert, "i-alert", "icon");
      add(alert, "span", "", view.note);
    }
    var f = add(panel, "form", "", "");
    var hub = field(f, "hub", "Site address", view.form && view.form.hub, "Copy it from the site’s Companion page.");
    hub.placeholder = "https://…";
    var game = field(f, "game", "Game folder", view.form && view.form.game,
      "The _forever_ folder inside World of Warcraft.");
    var browse = button(game.parentNode, "Browse…", true, "i-folder");
    browse.addEventListener("click", function () {
      tauri.core.invoke("pick_folder").then(function (path) { if (path) { game.value = path; } }).catch(function () {});
    });
    var actions = add(f, "div", "actions", "");
    var go = button(actions, "Connect", false);
    f.addEventListener("submit", function (event) {
      event.preventDefault();
      go.disabled = true;
      tauri.core.invoke("connect", { hub: hub.value.trim(), game: game.value.trim() })
        .catch(function () { go.disabled = false; });
    });
    // After a failed Connect the keyboard starts at the message; on a fresh form, at the address.
    if (alert) { alert.focus(); } else if (!hub.value) { hub.focus(); }
  }

  function copy(text, b) {
    var said = b.lastChild;
    Promise.resolve().then(function () { return navigator.clipboard.writeText(text); }).then(function () {
      said.textContent = "Copied";
      setTimeout(function () { said.textContent = "Copy"; }, 1600);
    }).catch(function () {
      window.getSelection().selectAllChildren(b.previousSibling);
    });
  }

  function linking(panel, view) {
    if (!view.code) {
      var box = add(panel, "div", "state", "");
      wait(box, "Connecting to the site…");
      return;
    }
    add(panel, "h1", "", "Approve this PC on the site");
    add(panel, "p", "lead", "Two steps in your browser. This window goes on by itself.");
    var steps = add(panel, "ol", "steps", "");
    var one = add(add(steps, "li", "", ""), "div", "grow", "");
    add(one, "span", "", "Open this page where you are logged in to the site.");
    var where = add(one, "div", "inline", "");
    add(where, "div", "address value grow", view.url);
    var b = button(where, "Copy", true, "i-copy");
    b.addEventListener("click", function () { copy(view.url, b); });
    var two = add(add(steps, "li", "", ""), "div", "grow", "");
    add(two, "span", "", "Press Link only if the site shows this code:");
    add(add(two, "div", "card", ""), "p", "code value", view.code);
    wait(panel, "Waiting for the site…");
  }

  function settings(view) {
    var away = view.state === "elsewhere";
    $("pc-badge").className = away ? "badge info" : "badge ok";
    $("pc-title").textContent = away ? "Synced in the background" : "Linked to the site";
    $("pc-sub").textContent = away
      ? "Another copy of the companion looks after this PC."
      : "Sends your characters and keeps the addon up to date.";
  }

  var tabs = Array.prototype.slice.call(document.querySelectorAll(".tab"));

  function select(name) {
    if (name === "settings") { readAutostart(); }
    shown = name;
    ["setup", "friends", "settings"].forEach(function (id) { $(id).hidden = id !== name; });
    tabs.forEach(function (tab) {
      var on = tab.dataset.view === name;
      tab.setAttribute("aria-selected", on ? "true" : "false");
      tab.tabIndex = on ? 0 : -1;
    });
  }

  function render(view) {
    var setup = view.state === "not_set_up" || view.state === "linking";
    $("bar").hidden = setup;
    if (setup) {
      var panel = $("setup");
      panel.textContent = "";
      if (view.state === "linking") { linking(panel, view); } else { form(panel, view); }
      select("setup");
      return;
    }
    friends(view);
    settings(view);
    if (shown === null || shown === "setup") { select("friends"); }
  }

  // Tabs: click, or the arrow keys, Home and End once one has focus.
  tabs.forEach(function (tab, i) {
    tab.addEventListener("click", function () { select(tab.dataset.view); });
    tab.addEventListener("keydown", function (event) {
      var to = { ArrowRight: i + 1, ArrowLeft: i - 1, Home: 0, End: tabs.length - 1 }[event.key];
      if (to === undefined) { return; }
      event.preventDefault();
      var next = tabs[(to + tabs.length) % tabs.length];
      select(next.dataset.view);
      next.focus();
    });
  });

  // Starting with the computer: the same setting as the tray menu's check item.
  var autostart = $("autostart");

  function readAutostart() {
    tauri.core.invoke("get_autostart").then(function (a) {
      autostart.checked = a.on;
      $("autostart-label").textContent = a.label;
    }).catch(function () {});
  }

  autostart.addEventListener("change", function () {
    tauri.core.invoke("set_autostart", { on: autostart.checked })
      .then(function (on) { autostart.checked = on; })
      .catch(function () { autostart.checked = !autostart.checked; });
  });

  tauri.app.getVersion().then(function (v) { $("version").textContent = "Forever Friends " + v; }).catch(function () {});

  // An app window, not a web page: no right-click menu, no reload, find or print.
  document.addEventListener("contextmenu", function (event) { event.preventDefault(); });
  document.addEventListener("keydown", function (event) {
    var key = event.key.toLowerCase();
    if (key === "f5" || ((event.ctrlKey || event.metaKey) && "rfpg".indexOf(key) >= 0 && key.length === 1)) {
      event.preventDefault();
    }
  });

  tauri.event.listen("view", function (event) { render(event.payload); });
  tauri.core.invoke("get_view").then(render).catch(function () {});
})();
