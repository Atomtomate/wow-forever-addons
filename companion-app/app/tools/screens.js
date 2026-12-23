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

const none = { id: 1, step: "", origin: "", member: "", note: null, notice: null };
const site = "https://friends.example.org";
const ask = (more) => ({ ...none, id: 2, step: "question", origin: site, ...more });
const setup = { ...base, state: "not_set_up", form: { hub: "", game: "C:\\Program Files (x86)\\World of Warcraft\\_forever_" } };
const longHost = "https://" + "friends-of-the-group-and-more-names".padEnd(52, "x") + ".example.org"; // 60 characters

// name: [view, what to do before the picture, the link overlay]
const shots = {
    "landing": [setup],
    "setup": [setup, (p) => p.click("text=Set up by hand")],
    "question": [setup, null, ask()],
    "question-long": [setup, null, ask({ origin: longHost })],
    "retry": [setup, null, { ...none, id: 3, step: "retry", origin: site, note: "Could not reach " + site + "." }],
    "is-that-you": [setup, null, { ...none, id: 4, step: "mine", origin: site, member: "Anna" }],
    "is-that-you-long": [setup, null, { ...none, id: 4, step: "mine", origin: longHost, member: "Ｗ".repeat(40) }],
    "folder": [{ ...setup, form: { hub: site, game: "", linked: true } }],
    "notice": [{ ...base, state: "list", count: 2, rows }, null, { ...none, notice: "Restart the game once. Forever Friends now starts with the computer; “Start with Windows” in Settings turns that off." }],
    "setup-error": [{
        ...base, state: "not_set_up", form: { hub: "https://friends.example.org", game: "D:\\Games\\WoW" },
        note: "That is not the game's _forever_ folder (it holds Interface and WTF). Pick the folder named _forever_ inside World of Warcraft.",
    }, (p) => p.click("text=Set up by hand")],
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

function bridge({ view, link }) {
    const answers = { get_view: view, get_link: link, get_autostart: { on: true, label: "Start with Windows" }, pick_folder: null };
    window.__calls = [];
    window.__on = {};
    window.__TAURI__ = {
        core: {
            invoke: (cmd, args) => {
                if (cmd === "answer") { window.__calls.push(args); }
                return cmd === "connect" ? new Promise(() => {}) : Promise.resolve(answers[cmd]);
            },
        },
        event: { listen: (name, fn) => { window.__on[name] = fn; return Promise.resolve(() => {}); } },
        app: { getVersion: () => Promise.resolve("0.0.1") },
    };
}

const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const check = (ok, what) => { if (!ok) { throw new Error("question: " + what); } };

// The rules of the question, against the fake bridge: what the member's hands can and cannot do.
async function rules(browser) {
    const [view, , link] = shots.question;
    const p = await (await browser.newContext({ viewport: { width: 440, height: 560 }, reducedMotion: "reduce" })).newPage();
    await p.addInitScript(bridge, { view, link });
    await p.goto(page);
    const calls = () => p.evaluate(() => window.__calls.map((c) => JSON.stringify(c)));
    const off = () => p.$eval("#link .button:not(.quiet)", (b) => b.disabled);
    await p.waitForSelector("text=Connect this PC to");
    check(await p.evaluate(() => document.activeElement.textContent === "Cancel"), "focus starts on Cancel");
    await p.evaluate(() => document.activeElement.blur());
    await p.keyboard.press("Enter");
    await p.click("#link .button:not(.quiet)", { force: true });
    check((await calls()).length === 0, "Enter or an early click sent an answer");
    await sleep(600);
    await p.evaluate(() => window.dispatchEvent(new Event("blur")));
    await sleep(600);
    await p.evaluate(() => window.dispatchEvent(new Event("focus")));
    await sleep(600);
    check(await off(), "blur did not start the second again");
    await sleep(600);
    check(!(await off()), "Connect stayed disabled after a second");
    await p.evaluate(() => { document.querySelector("#link .quiet").dataset.drawn = "yes"; window.__on.link({ payload: { id: 2, step: "question", origin: "", member: "", note: null, notice: null } }); });
    check(await p.$eval("#link .quiet", (b) => b.dataset.drawn === "yes"), "the same id was drawn again");
    await p.focus("#link .button:not(.quiet)");
    await p.keyboard.press("Enter");
    check((await calls()).length === 0, "Enter on an enabled Connect sent an answer");
    await p.click("#link .button:not(.quiet)");
    check((await calls()).join() === '{"id":2,"kind":"connect"}', "a click did not send one connect");
    await p.keyboard.press("Escape");
    check((await calls()).pop() === '{"id":2,"kind":"leave"}', "Escape did not send leave");
    const sent = (await calls()).length;
    await p.focus("#link .quiet");
    await p.keyboard.press("Enter");
    check((await calls()).length === sent + 1, "Enter on Cancel did not cancel");
}

async function shoot(browser, name, [view, act, link], scheme, scale) {
    const context = await browser.newContext({ viewport: { width: 440, height: 560 }, deviceScaleFactor: scale, colorScheme: scheme, reducedMotion: "reduce" });
    const p = await context.newPage();
    await p.addInitScript(bridge, { view, link: link || none });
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
    await rules(browser);
    await browser.close();
    console.log(done.join("\n"));
})();
