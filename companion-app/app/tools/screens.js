"use strict";
// Shoots the window in every state, light and dark, from ui/ with a fake Tauri bridge and made-up
// friends. A maintainer runs it by hand after changing the look and commits the pictures; nothing
// runs it in a build. Segoe UI is not on Linux: Inter stands in for it when present.
//
//   node companion-app/app/tools/screens.js [output folder]   (default docs/screenshots/companion-app)

const fs = require("fs");
const path = require("path");
const { chromium } = require("playwright");

const root = path.join(__dirname, "..", "..", "..");
const out = path.resolve(process.argv[2] || path.join(root, "docs", "screenshots", "companion-app"));
const page = "file://" + path.join(__dirname, "..", "ui", "index.html");

const rows = [
    { name: "Mira", in_game: true, character: "Sunfeather" },
    { name: "Jonas", in_game: true, character: "Brightoak" },
    { name: "Elif", in_game: false, character: "Quillwhisper" },
    { name: "Tom", in_game: false, character: "Ironvale" },
    { name: "Dad", in_game: false, character: "Stonebrook" },
    { name: "Sanne", in_game: false, character: null },
];
const away = rows.map((r) => ({ ...r, in_game: false }));
const base = { count: null, rows: [], note: null, form: null, code: null, url: null };

// name: [view, what to do before the picture]
const shots = {
    "setup": [{ ...base, state: "not_set_up", form: { hub: "", game: "C:\\Program Files (x86)\\World of Warcraft\\_forever_" } }],
    "setup-error": [{
        ...base, state: "not_set_up", form: { hub: "https://friends.example.org", game: "D:\\Games\\WoW" },
        note: "That is not the game's _forever_ folder (it holds Interface and WTF). Pick the folder named _forever_ inside World of Warcraft.",
    }],
    "linking-connecting": [{ ...base, state: "linking" }],
    "linking-code": [{ ...base, state: "linking", code: "HKRT-BCDF", url: "https://friends.example.org/companion/link?code=HKRT-BCDF" }],
    "starting": [{ ...base, state: "starting" }],
    "friends": [{ ...base, state: "list", count: 2, rows }],
    "friends-nobody-in-game": [{ ...base, state: "list", count: 0, rows: away }],
    "friends-older-hub": [{ ...base, state: "list", count: null, rows: away }],
    "friends-empty": [{ ...base, state: "list", count: 0, rows: [] }],
    "elsewhere": [{ ...base, state: "elsewhere" }],
    "settings": [{ ...base, state: "list", count: 2, rows }, async (p) => {
        await p.click("#tab-settings");
        await p.mouse.move(400, 500);
    }],
    "keyboard-focus": [{ ...base, state: "list", count: 2, rows }, async (p) => {
        await p.keyboard.press("Tab");
        await p.keyboard.press("ArrowRight");
    }],
};

function bridge(view) {
    const answers = { get_view: view, get_autostart: { on: true, label: "Start with Windows" }, pick_folder: null };
    window.__TAURI__ = {
        core: { invoke: (cmd) => (cmd === "connect" ? new Promise(() => {}) : Promise.resolve(answers[cmd])) },
        event: { listen: () => Promise.resolve(() => {}) },
        app: { getVersion: () => Promise.resolve("0.0.1") },
    };
}

async function shoot(browser, name, [view, act], scheme, scale) {
    const context = await browser.newContext({ viewport: { width: 440, height: 560 }, deviceScaleFactor: scale, colorScheme: scheme, reducedMotion: "reduce" });
    const p = await context.newPage();
    await p.addInitScript(bridge, view);
    await p.goto(page);
    await p.addStyleTag({ content: ':root { --font: "Segoe UI", Inter, sans-serif; }' });
    if (act) { await act(p); }
    await p.waitForTimeout(100);
    const file = path.join(out, `${name}-${scheme}${scale === 1 ? "" : "@" + scale + "x"}.png`);
    await p.screenshot({ path: file });
    await context.close();
    return path.relative(root, file);
}

(async () => {
    fs.mkdirSync(out, { recursive: true });
    const browser = await chromium.launch();
    const done = [];
    for (const [name, shot] of Object.entries(shots)) {
        for (const scheme of ["light", "dark"]) { done.push(await shoot(browser, name, shot, scheme, 1)); }
    }
    // Windows scaling: the same layout in more pixels; the pictures show text and icons stay sharp.
    for (const scale of [1.5, 2]) { done.push(await shoot(browser, "friends", shots.friends, "light", scale)); }
    done.push(await shoot(browser, "setup", shots.setup, "dark", 2));
    await browser.close();
    console.log(done.join("\n"));
})();
