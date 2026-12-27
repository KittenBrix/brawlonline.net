#!/usr/bin/env python3
"""Asks the launcher running in an emulator for the Skins page's things, as the page does (android.yml's smoke job).

    python3 android-skins-check.py [--install]

The emulator's system lets a WebView be debugged, so this runs in the launcher's own page: the page's request goes
through the bridge to libbrawlskins.so. A library that doesn't load or answer is an error (exit 1). GameBanana is a
site of others: its lists, and with --install a skin of it, are tried and only said. The stages and music are read off
Project+'s card, which an emulator may not have: only that their endpoints are there is asked. Needs websocket-client.
"""
import json
import subprocess
import sys
import time
import urllib.request

import websocket

PKG = "net.brawlonline.emissary"


def adb(*args):
    return subprocess.run(["adb", *args], capture_output=True, text=True).stdout


def page():
    for _ in range(12):
        pid = adb("shell", "pidof", PKG).split()
        if pid:
            adb("forward", "tcp:9222", f"localabstract:webview_devtools_remote_{pid[0]}")
            try:
                for tab in json.load(urllib.request.urlopen("http://127.0.0.1:9222/json", timeout=5)):
                    if tab.get("type") == "page" and tab.get("webSocketDebuggerUrl"):
                        return websocket.create_connection(tab["webSocketDebuggerUrl"], timeout=150, suppress_origin=True)
            except OSError:
                pass
        time.sleep(5)
    return None


def main():
    ws = page()
    if ws is None:
        print("::warning::skins: the launcher's page can't be debugged here, so its library was not asked")
        return 0
    calls = 0

    def send(method, **params):
        nonlocal calls
        calls += 1
        ws.send(json.dumps({"id": calls, "method": method, "params": params}))
        while True:
            got = json.loads(ws.recv())
            if got.get("id") == calls:
                return got.get("result", got)

    def run(js):
        """The JSON of what `js` (an expression) resolves to, or its error's text."""
        got = send("Runtime.evaluate", awaitPromise=True, returnByValue=True,
                   expression=f"(async()=>{js})().then(v=>JSON.stringify({{ok:v}}),e=>JSON.stringify({{error:String(e)}}))")
        value = got.get("result", {}).get("value")
        return json.loads(value) if value else {"error": json.dumps(got)[:600]}

    skins = "window.launcher.skins"
    print("skins: the page is", run("location.href").get("ok"))
    library = run(f"{skins}.library()")
    print("skins: library", json.dumps(library)[:300])
    if "ok" not in library:
        print("::error::skins: the library doesn't answer: " + library["error"])
        return 1

    here = {
        "texture packs": f"{skins}.texturePacks()",
        "HD textures": f"{skins}.hdTexturesState()",
        "stages": "window.launcher.stages.library('pplus')",
        "music": "window.launcher.music.state('pplus')",
        "songs of GameBanana": "window.launcher.music.listing()",
    }
    for what, js in here.items():
        got = run(js)
        print(f"skins: {what}", json.dumps(got)[:300])
        if "Not available on Android" in got.get("error", "") or "TypeError" in got.get("error", ""):
            print(f"::error::skins: no {what}: " + got["error"])
            return 1

    query = {"sort": "popular", "search": "", "kind": None, "featured": False, "since": None}
    listing = run(f"(async()=>(await {skins}.listing({json.dumps(query)},1)))()")
    items = listing.get("ok", {}).get("items", []) if isinstance(listing.get("ok"), dict) else []
    print(f"skins: GameBanana's list: {len(items)} mods", "" if items else json.dumps(listing)[:500])
    if "--install" in sys.argv and items:
        for item in items[:3]:
            got = run(f"{skins}.installListing({json.dumps(item)})")
            result = got.get("ok") or {}
            print("skins: install", item.get("name"), "->", [s["name"] for s in result.get("added", [])] or json.dumps(got)[:500])
        library = run(f"{skins}.library()")
        have = library.get("ok", {}).get("skins", [])
        print("skins: in the library now:", [(s["name"], s["enabled"]) for s in have])
        run("location.hash='#/main/skins'")
        time.sleep(8)
        said = "document.querySelector('[data-testid=skins-page]')?.innerText"
        print("skins: the page says", json.dumps(run(said))[:900])
        for tab in ["textures", "stages", "music"]:
            run(f"document.querySelector('[data-testid=skins-tab-{tab}]')?.click()")
            time.sleep(3)
            print(f"skins: {tab}:", json.dumps(run(said))[:500])
    ws.close()
    return 0


if __name__ == "__main__":
    sys.exit(main())
