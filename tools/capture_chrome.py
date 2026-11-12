#!/usr/bin/env python3
import asyncio
import base64
import json
import subprocess
import time
import urllib.request
import websockets

async def capture():
    # Start Chrome headless
    chrome_proc = subprocess.Popen([
        "google-chrome",
        "--headless=new",
        "--remote-debugging-port=9222",
        "--disable-gpu",
        "--no-sandbox",
        "--hide-scrollbars",
        "--window-size=1280,900"
    ], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    
    try:
        # Wait for debugging port
        ws_url = None
        for _ in range(30):
            try:
                with urllib.request.urlopen("http://127.0.0.1:9222/json") as resp:
                    tabs = json.loads(resp.read().decode())
                    if tabs:
                        ws_url = tabs[0]["webSocketDebuggerUrl"]
                        break
            except Exception:
                await asyncio.sleep(0.2)
                
        if not ws_url:
            raise RuntimeError("Could not connect to Chrome DevTools")
            
        async with websockets.connect(ws_url, max_size=50*1024*1024) as ws:
            msg_id = 0
            async def send(method, params=None):
                nonlocal msg_id
                msg_id += 1
                curr_id = msg_id
                req = {"id": curr_id, "method": method}
                if params:
                    req["params"] = params
                await ws.send(json.dumps(req))
                while True:
                    resp = json.loads(await ws.recv())
                    if resp.get("id") == curr_id:
                        return resp.get("result", {})

            await send("Page.enable")
            await send("DOM.enable")
            await send("CSS.enable")
            await send("Runtime.enable")
            
            # Navigate to rust-lang
            print("Navigating Chrome to https://www.rust-lang.org/...")
            nav_res = await send("Page.navigate", {"url": "https://www.rust-lang.org/"})
            
            # Wait for load event
            await asyncio.sleep(3.0)
            
            # Get scroll height and layout metrics
            metrics = await send("Page.getLayoutMetrics")
            content_size = metrics.get("contentSize", {})
            width = int(content_size.get("width", 1280))
            height = int(content_size.get("height", 3326))
            print(f"Chrome content dimensions: {width}x{height}")
            
            # Set device metrics override to ensure 1280 width and capture full page
            await send("Emulation.setDeviceMetricsOverride", {
                "width": 1280,
                "height": height,
                "deviceScaleFactor": 1,
                "mobile": False
            })
            await asyncio.sleep(1.0)
            
            # Capture full-page screenshot
            print("Capturing full-page screenshot...")
            ss_res = await send("Page.captureScreenshot", {
                "format": "png",
                "captureBeyondViewport": True,
                "clip": {
                    "x": 0,
                    "y": 0,
                    "width": 1280,
                    "height": height,
                    "scale": 1
                }
            })
            data = base64.b64decode(ss_res["data"])
            with open("/tmp/rust_chrome_full.png", "wb") as f:
                f.write(data)
            print("Saved Chrome full page to /tmp/rust_chrome_full.png")
            
            # Query key elements to inspect computed styles & geometry
            js_query = """
            (() => {
                const getInfo = (selector) => {
                    const el = document.querySelector(selector);
                    if (!el) return null;
                    const r = el.getBoundingClientRect();
                    const s = window.getComputedStyle(el);
                    return {
                        selector,
                        tag: el.tagName,
                        rect: { x: r.x, y: r.y + window.scrollY, width: r.width, height: r.height },
                        color: s.color,
                        backgroundColor: s.backgroundColor,
                        fontFamily: s.fontFamily,
                        fontSize: s.fontSize,
                        fontWeight: s.fontWeight,
                        lineHeight: s.lineHeight,
                        padding: s.padding,
                        margin: s.margin,
                        border: s.border,
                        borderRadius: s.borderRadius,
                        display: s.display,
                        flexDirection: s.flexDirection,
                        justifyContent: s.justifyContent,
                        alignItems: s.alignItems
                    };
                };
                return {
                    header: getInfo("header"),
                    nav: getInfo("nav"),
                    logo: getInfo("nav a.brand"),
                    languageSelect: getInfo("select#language-nav"),
                    hero: getInfo("section.hero"),
                    heroTitle: getInfo("section.hero h1"),
                    heroSubtitle: getInfo("section.hero p.tagline, section.hero h2, section.hero p"),
                    heroButton: getInfo("section.hero a.button, a.button-download, section.hero .button"),
                    version: getInfo("section.hero .version, section.hero p.version"),
                    whyRust: getInfo("section.pitch"),
                    card1: getInfo("section.pitch .pitch:nth-of-type(1), section.pitch div:nth-child(1)"),
                    codeBlock: getInfo("pre code, pre"),
                    footer: getInfo("footer")
                };
            })()
            """
            eval_res = await send("Runtime.evaluate", {
                "expression": js_query,
                "returnByValue": True
            })
            elements_info = eval_res.get("result", {}).get("value", {})
            with open("/tmp/chrome_elements.json", "w") as f:
                json.dump(elements_info, f, indent=2)
            print("Saved Chrome elements info to /tmp/chrome_elements.json")

    finally:
        chrome_proc.terminate()
        try:
            chrome_proc.wait(timeout=3)
        except Exception:
            chrome_proc.kill()

if __name__ == "__main__":
    asyncio.run(capture())
