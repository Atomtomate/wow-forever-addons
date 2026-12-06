"use strict";

// Rust sends the whole state; this draws it. Everything that came from outside is written with
// textContent, never as markup.
(function () {
  var tauri = window.__TAURI__;
  var notes = {
    starting: "Getting the list from the site…",
    not_set_up: "This PC is not set up yet. Setting up in this window is not ready yet; on Linux or a Steam Deck, run \u201Cforever-friends-headless setup\u201D once.",
    elsewhere: "The companion already runs in the background on this PC. This window will take over when it stops.",
    unlinked: "This PC is no longer linked. Run setup again."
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
      add(li, "span", "dim", row.character ? "in game, last on " + row.character : "in game");
    } else if (row.character) {
      add(li, "span", "dim", "main: " + row.character);
    }
  }

  function group(parent, title, rows) {
    if (title) { add(parent, "h2", "", title); }
    var ul = add(parent, "ul", "", "");
    rows.forEach(function (row) { person(ul, row); });
  }

  function render(view) {
    var list = document.getElementById("list");
    list.textContent = "";
    document.getElementById("note").textContent = notes[view.state] || "";
    if (view.state !== "list") { return; }
    if (view.count === null) {
      group(list, "", view.rows);
      return;
    }
    group(list, "In game", view.rows.filter(function (r) { return r.in_game; }));
    group(list, "Everyone", view.rows.filter(function (r) { return !r.in_game; }));
  }

  // No right-click menu: this is an app window, not a web page.
  document.addEventListener("contextmenu", function (event) { event.preventDefault(); });

  tauri.event.listen("view", function (event) { render(event.payload); });
  tauri.core.invoke("get_view").then(render).catch(function () {});
})();
