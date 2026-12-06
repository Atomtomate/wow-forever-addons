"use strict";
// Draws every icon file the app ships from the two SVG sources in ../icons, and writes the
// .ico and .icns containers itself (both are a small header around PNGs). A maintainer runs it
// by hand after changing an SVG and commits the output; nothing runs it in a build.
//
//   node companion-app/app/tools/icons.js
//
// Needs Playwright's Chromium (`npm i -g playwright && npx playwright install chromium`).

const fs = require("fs");
const path = require("path");
const { chromium } = require("playwright");

const dir = path.join(__dirname, "..", "icons");
const big = fs.readFileSync(path.join(dir, "icon.svg"), "utf8");
const small = fs.readFileSync(path.join(dir, "tray.svg"), "utf8");

// Up to 32 px the heavier small mark reads better than the big one scaled down.
const sourceFor = (size) => (size <= 32 ? small : big);

async function render(page, svg, size) {
    const sized = svg.replace(/width="\d+" height="\d+"/, `width="${size}" height="${size}"`);
    await page.setViewportSize({ width: size, height: size });
    await page.setContent(`<style>html,body{margin:0;background:transparent}svg{display:block}</style>${sized}`);
    return page.screenshot({ omitBackground: true, clip: { x: 0, y: 0, width: size, height: size } });
}

function ico(images) {
    const head = Buffer.alloc(6 + 16 * images.length);
    head.writeUInt16LE(1, 2);
    head.writeUInt16LE(images.length, 4);
    let offset = head.length;
    images.forEach(([size, png], i) => {
        const at = 6 + 16 * i;
        head.writeUInt8(size >= 256 ? 0 : size, at);
        head.writeUInt8(size >= 256 ? 0 : size, at + 1);
        head.writeUInt16LE(1, at + 4);
        head.writeUInt16LE(32, at + 6);
        head.writeUInt32LE(png.length, at + 8);
        head.writeUInt32LE(offset, at + 12);
        offset += png.length;
    });
    return Buffer.concat([head, ...images.map(([, png]) => png)]);
}

function icns(entries) {
    const blocks = entries.map(([type, png]) => {
        const block = Buffer.alloc(8);
        block.write(type, 0, "ascii");
        block.writeUInt32BE(png.length + 8, 4);
        return Buffer.concat([block, png]);
    });
    const head = Buffer.alloc(8);
    head.write("icns", 0, "ascii");
    head.writeUInt32BE(8 + blocks.reduce((n, b) => n + b.length, 0), 4);
    return Buffer.concat([head, ...blocks]);
}

(async () => {
    const browser = await chromium.launch();
    const page = await browser.newPage({ deviceScaleFactor: 1 });
    const png = {};
    for (const size of [16, 24, 32, 48, 64, 128, 256, 512, 1024]) {
        png[size] = await render(page, sourceFor(size), size);
    }
    await browser.close();

    const write = (name, data) => fs.writeFileSync(path.join(dir, name), data);
    write("32x32.png", png[32]);
    write("128x128.png", png[128]);
    write("128x128@2x.png", png[256]);
    write("icon.png", png[512]);
    write("icon.ico", ico([16, 24, 32, 48, 64, 256].map((s) => [s, png[s]])));
    write("icon.icns", icns([
        ["icp4", png[16]], ["ic11", png[32]], ["icp5", png[32]], ["ic12", png[64]],
        ["ic07", png[128]], ["ic08", png[256]], ["ic13", png[256]], ["ic09", png[512]],
        ["ic14", png[512]], ["ic10", png[1024]],
    ]));
    console.log("wrote", fs.readdirSync(dir).join(" "));
})();
