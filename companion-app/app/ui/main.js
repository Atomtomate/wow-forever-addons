"use strict";

// Rust sends the whole state; this draws it. Everything that came from outside is written with
// textContent, never as markup.
(function () {
  var tauri = window.__TAURI__;
  var notes = {
    starting: "Getting the list from the site\u2026",
    elsewhere: "The companion already runs in the background on this PC. This window will take over when it stops."
  };

  function add(parent, tag, className, text) {
    var node = document.createElement(tag);
    if (className) { node.className = className; }
    node.textContent = text;
    parent.appendChild(node);
    return node;
  }

  function person(parent, row) {
    var li = add(parent, "li", "", "");
    add(li, "span", "name", row.name);
    if (row.in_game) {
      var said = "in game";
      if (row.character) { said += ", last on " + row.character; } // D8 revised 2026-12-06: delete this line to drop the character
      add(li, "span", "dim", said);
    } else if (row.character) {
      add(li, "span", "dim", "main: " + row.character);
    }
  }

  function group(parent, title, rows) {
    if (title) { add(parent, "h2", "", title); }
    var ul = add(parent, "ul", "", "");
    rows.forEach(function (row) { person(ul, row); });
  }

  function field(parent, label, value) {
    var wrap = add(parent, "label", "", label);
    var input = document.createElement("input");
    input.type = "text";
    input.value = value || "";
    input.spellcheck = false;
    wrap.appendChild(input);
    return input;
  }

  function setUp(list, view) {
    add(list, "p", "", "To see your friends, link this PC to the site once.");
    var hub = field(list, "The site\u2019s address, for example https://example.org", view.form.hub);
    var game = field(list, "The game folder (the _forever_ folder inside World of Warcraft)", view.form.game);
    var choose = add(list, "button", "quiet", "Choose\u2026");
    choose.addEventListener("click", function () {
      tauri.core.invoke("pick_folder").then(function (path) { if (path) { game.value = path; } }).catch(function () {});
    });
    var go = add(list, "button", "", "Connect");
    go.addEventListener("click", function () {
      go.disabled = true;
      tauri.core.invoke("connect", { hub: hub.value.trim(), game: game.value.trim() }).catch(function () { go.disabled = false; });
    });
  }

  function linking(list, view) {
    if (!view.code) { return; }
    add(list, "p", "code", view.code);
    add(list, "p", "", "On the site, log in, open the page below and press Link. This window goes on by itself.");
    add(list, "p", "address", view.url);
  }

  function render(view) {
    var list = document.getElementById("list");
    list.textContent = "";
    document.getElementById("note").textContent = view.note || notes[view.state] || "";
    if (view.state === "not_set_up") { setUp(list, view); }
    if (view.state === "linking") {
      if (!view.code) { document.getElementById("note").textContent = "Connecting to the site\u2026"; }
      linking(list, view);
    }
    if (view.state !== "list") { return; }
    var here = view.rows.filter(function (r) { return r.in_game; });
    var rest = view.rows.filter(function (r) { return !r.in_game; });
    if (!here.length) {
      group(list, "", rest);
      return;
    }
    group(list, "In game", here);
    group(list, "Everyone else", rest);
  }

  // No right-click menu: this is an app window, not a web page.
  document.addEventListener("contextmenu", function (event) { event.preventDefault(); });

  tauri.event.listen("view", function (event) { render(event.payload); });
  tauri.core.invoke("get_view").then(render).catch(function () {});
})();
