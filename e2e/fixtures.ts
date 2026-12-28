import { test as base, expect, chromium, type Page } from "@playwright/test";
import { spawn } from "node:child_process";
import fs from "node:fs";
import path from "node:path";
import ffmpegPath from "ffmpeg-static";

// app built with dx, so css + images are there
const APP =
  process.env.KUHKEY_APP ??
  path.join(__dirname, "..", "target", "dx", "kuhkey_desktop", "debug", "windows", "app", "kuhkey_desktop.exe");

const PORT = 9222;
const CDP = `http://127.0.0.1:${PORT}`;

// is a webview listening on the debug port?
async function cdpIsUp(): Promise<boolean> {
  try {
    const res = await fetch(`${CDP}/json/version`);
    return res.ok;
  } catch {
    return false;
  }
}

// video makes tests ~10x slower, so only on CI or with VIDEO=1
const recordVideo = !!process.env.CI || !!process.env.VIDEO;

// second video of the whole screen, for debugging: windows / dialogs outside the webview,
// or what was on screen when the app never came up. on CI or with SCREEN_VIDEO=1 (records your whole desktop!)
// ffmpeg can only grab the screen like this on windows
const recordScreen = process.platform === "win32" && (!!process.env.CI || !!process.env.SCREEN_VIDEO);

// records the whole screen into an mp4, returns a function that stops it.
// ffmpeg is from ffmpeg-static, the one playwright brings can't grab the screen
async function startScreenRecording(file: string): Promise<() => Promise<boolean>> {
  if (!ffmpegPath) {
    console.warn("no ffmpeg for this platform, no screen video");
    return async () => false;
  }

  const ffmpeg = spawn(ffmpegPath, [
    "-hide_banner", "-loglevel", "error",
    "-f", "gdigrab", "-framerate", "10", "-i", "desktop",
    // h264 needs an even width + height
    "-vf", "pad=ceil(iw/2)*2:ceil(ih/2)*2",
    "-c:v", "libx264", "-preset", "ultrafast", "-pix_fmt", "yuv420p",
    // written to disk in 2s parts, so the video still plays if ffmpeg gets killed
    "-tune", "zerolatency", "-g", "20", "-movflags", "frag_keyframe+empty_moov", "-flush_packets", "1",
    "-y", file,
  ], { stdio: ["pipe", "ignore", "pipe"] });

  let errors = "";
  ffmpeg.stderr.on("data", (chunk) => (errors += chunk));
  // writing "q" when ffmpeg is already gone would crash the test run
  ffmpeg.stdin.on("error", () => {});
  let exited = false;
  const exit = new Promise<void>((done) => {
    ffmpeg.on("exit", () => done());
    // ffmpeg didnt start at all, error comes instead of exit
    ffmpeg.on("error", (err) => {
      errors += err.message;
      done();
    });
  }).then(() => (exited = true));

  // wait till ffmpeg wrote the first frame, else the app start is missing in the video
  const start = Date.now();
  while (!exited && Date.now() - start < 10_000 && !(fs.existsSync(file) && fs.statSync(file).size > 0)) {
    await new Promise((done) => setTimeout(done, 100));
  }

  return async () => {
    if (!exited) {
      // q = stop and finish the file
      ffmpeg.stdin.end("q");
      const timeout = new Promise((done) => setTimeout(done, 10_000));
      await Promise.race([exit, timeout]);
      if (!exited) {
        ffmpeg.kill();
        await exit;
      }
    }
    const ok = fs.existsSync(file) && fs.statSync(file).size > 0;
    if (!ok) {
      console.warn(`screen video failed: ${errors.trim() || "ffmpeg wrote nothing"}`);
    }
    return ok;
  };
}

// vaults are real files in the real data dir, windows doesnt let us move it with an env var.
// the vault name is plain text in the file, so this only deletes the vaults from one test
function deleteVault(name: string) {
  const dir = path.join(process.env.APPDATA!, "de.kuhkey");
  if (!fs.existsSync(dir)) return;
  for (const file of fs.readdirSync(dir)) {
    const vault = path.join(dir, file);
    if (file.endsWith(".barn") && fs.readFileSync(vault).includes(name)) {
      fs.rmSync(vault);
    }
  }
}

// a named part of a test: shows up in the report and as a caption in the video
type Step = (title: string, body: () => Promise<void>) => Promise<void>;

// big readable text in a dark bar at the bottom of the video
function captionHtml(text: string): string {
  return `<div style="position: absolute; left: 0; right: 0; bottom: 0; padding: 14px 18px;
    background: rgba(0, 0, 0, 0.78); color: white; font: 600 22px system-ui, sans-serif;
    text-align: center;">${text}</div>`;
}

export const test = base.extend<{ vault: string; screen: void; app: Page; step: Step }>({
  // name for the vault of this test, the test has to create it.
  // vaults stay on disk, so every test needs its own name and it gets deleted at the end
  vault: async ({}, use) => {
    const name = `Test vault ${Date.now()}`;
    await use(name);
    deleteVault(name);
  },

  // starts before the app and stops after the app is closed again, also when the app didnt start
  screen: async ({}, use, testInfo) => {
    if (!recordScreen) {
      await use(undefined);
      return;
    }
    const file = testInfo.outputPath("screen.mp4");
    const stop = await startScreenRecording(file);
    await use(undefined);
    if (await stop()) {
      await testInfo.attach("screen", { path: file, contentType: "video/mp4" });
    }
  },

  // screen is only here so it records the whole life of the app
  app: async ({ screen }, use, testInfo) => {
    if (await cdpIsUp()) {
      throw new Error(`something already uses port ${PORT}, close the other kuhkey first`);
    }

    // app output goes into a file, so we see why it broke
    const logFile = testInfo.outputPath("app.log");
    const log = fs.openSync(logFile, "w");

    // fresh app for every test so nothing carries over
    const proc = spawn(APP, [], {
      cwd: path.dirname(APP),
      stdio: ["ignore", log, log],
      // debug builds open the webview debug port with this
      env: { ...process.env, KUHKEY_DEBUG_PORT: String(PORT) },
    });

    let exited = false;
    proc.on("exit", () => (exited = true));

    // wait till the webview opened the debug port, or the app died
    // first start on a fresh ci machine can be slow
    const start = Date.now();
    while (!exited && Date.now() - start < 60_000 && !(await cdpIsUp())) {
      await new Promise((done) => setTimeout(done, 250));
    }
    if (!(await cdpIsUp())) {
      const why = exited ? "app closed right away" : "no debug port after 60s";
      proc.kill();
      throw new Error(`${why}, app.log:\n${fs.readFileSync(logFile, "utf8")}`);
    }

    // SLOWMO=500 waits 500ms after every click / fill so you can watch
    const browser = await chromium.connectOverCDP(CDP, { slowMo: Number(process.env.SLOWMO ?? 0) });
    const context = browser.contexts()[0];
    const page = context.pages()[0] ?? (await context.waitForEvent("page"));

    // on ci we connect so early that the webview still shows an empty start page,
    // so wait till dioxus rendered the app into #main
    await page.locator("#main > *").first().waitFor({ timeout: 30_000 });

    const video = testInfo.outputPath("video.webm");

    // has to start before the trace, else it gets the smaller trace frames
    if (recordVideo) {
      // video has to be the same size as the window, else there is a gray box.
      // wait till the size stayed the same 3 times in a row, to be safe
      let width = 0;
      let height = 0;
      let same = 0;
      while (same < 3) {
        await page.waitForTimeout(200);
        const w = await page.evaluate(() => window.innerWidth);
        const h = await page.evaluate(() => window.innerHeight);
        if (w === width && h === height) {
          same++;
        } else {
          width = w;
          height = h;
          same = 0;
        }
      }
      await page.screencast.start({ path: video, size: { width, height } });
    }

    // record every step (screenshots + dom), only kept when the test fails
    await context.tracing.start({ screenshots: true, snapshots: true });

    if (recordVideo) {
      // pointer + pink box around what gets clicked / filled.
      // no action text, the step captions explain whats happening
      await page.screencast.showActions({
        style: {
          point: "width: 14px; height: 14px; border-radius: 50%; background: rgba(232, 93, 155, 0.8)",
          highlight: "outline: 3px solid #e85d9b; border-radius: 8px; background: rgba(232, 93, 155, 0.12)",
          title: "display: none",
        },
      });
      await page.screencast.showChapter(testInfo.title, { duration: 1500 });
    }

    await use(page);

    const failed = testInfo.status !== testInfo.expectedStatus;

    if (recordVideo) {
      // end card, so you see right away if it worked
      if (failed) {
        // first line of the error, without the terminal colors
        const msg = (testInfo.error?.message ?? "").split("\n")[0].replace(/\x1b\[[0-9;]*m/g, "");
        await page.screencast.showChapter("❌ failed", { description: msg, duration: 3000 });
      } else {
        await page.screencast.showChapter("✅ passed", { duration: 1500 });
      }
      // a bit of the last screen without the card on top
      await page.waitForTimeout(1500);
      await page.screencast.stop();
      await testInfo.attach("video", { path: video, contentType: "video/webm" });
    }

    if (failed) {
      // how the app looked when it failed
      const shot = testInfo.outputPath("fail.png");
      await page.screenshot({ path: shot });
      await testInfo.attach("screenshot", { path: shot, contentType: "image/png" });

      const trace = testInfo.outputPath("trace.zip");
      await context.tracing.stop({ path: trace });
      await testInfo.attach("trace", { path: trace, contentType: "application/zip" });
    } else {
      await context.tracing.stop();
    }

    // only disconnects, the app keeps running
    await browser.close();

    // KEEP_OPEN=1 leaves the app open after a fail so you can look around
    if (failed && process.env.KEEP_OPEN) {
      console.log("test failed, app stays open. close the kuhkey window to go on");
      testInfo.setTimeout(0); // wait as long as you want
      await new Promise((done) => proc.on("exit", done));
    }

    proc.kill();

    // wait till the old webview is gone, else the next test talks to it
    await expect.poll(cdpIsUp, { timeout: 20_000 }).toBe(false);
  },

  step: async ({ app }, use) => {
    await use(async (title, body) => {
      await base.step(title, async () => {
        if (!recordVideo) {
          await body();
          return;
        }
        const caption = await app.screencast.showOverlay(captionHtml(title));
        // a moment to read it before things happen
        await app.waitForTimeout(700);
        await body();
        // when body fails the caption stays, so the video shows which step broke
        await caption.dispose();
      });
    });
  },
});

export { expect };
