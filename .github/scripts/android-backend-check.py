#!/usr/bin/env python3
"""Turns the desktop's backend on in the launcher running in an emulator, asks it for what the pages open with, and turns
it off again (android.yml's smoke job; docs/design/android-backend.md). Exit 1: it does not work in this build."""
import importlib.util
import json
import pathlib
import sys
import time

skins = pathlib.Path(__file__).with_name("android-skins-check.py")
spec = importlib.util.spec_from_file_location("page", skins)
app = importlib.util.module_from_spec(spec)
sys.argv, kept = [str(skins)], sys.argv
spec.loader.exec_module(app)


def ask(js):
    """What `js` resolves to in the launcher's page as it is now (it is another page after each restart)."""
    ws = app.page()
    if ws is None:
        raise SystemExit("the launcher's page can't be asked")
    ws.send(json.dumps({"id": 1, "method": "Runtime.evaluate", "params": {
        "awaitPromise": True, "returnByValue": True,
        "expression": f"(async()=>{js})().then(v=>JSON.stringify({{ok:v}}),e=>JSON.stringify({{error:String(e)}}))"}}))
    while (got := json.loads(ws.recv())).get("id") != 1:
        pass
    ws.close()
    value = got.get("result", {}).get("result", {}).get("value")
    return json.loads(value) if value else {"error": json.dumps(got)[:400]}


def switch(on):
    # (Its answer may not come: the app ends to start anew.)
    ask(f"(void window.__androidLauncher.callApp('android:backend',{{on:{json.dumps(on)}}}),1)")
    time.sleep(30)
    state = ask("window.__androidLauncher.callApp('android:backend',{})")
    print("backend:", "on" if on else "off", json.dumps(state))
    return state.get("ok", {}).get("on") is on and not state["ok"]["problem"]


if __name__ == "__main__":
    fine = switch(True)
    if fine:
        for name in ("mods_getState", "getRenderJobs", "listNetplayNetworks", "getAppSettingsSync"):
            got = ask(f"window.__androidLauncher.callApp('{name}',{{}})")
            print(f"backend: {name}", json.dumps(got)[:300])
            fine = "error" not in got and fine
        settings = ask("window.__androidLauncher.ipcRenderer.sendSync('getAppSettingsSync').settings.interfaceZoom")
        print("backend: the settings:", settings)
        fine = isinstance(settings.get("ok"), (int, float)) and fine
    fine = switch(False) and fine
    sys.exit(0 if fine else 1)
