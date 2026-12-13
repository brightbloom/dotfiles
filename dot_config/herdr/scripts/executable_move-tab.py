#!/usr/bin/env python3
"""Pick a workspace and move the focused tab into it, like tmux's move-window.

herdr has no cross-workspace tab move (tab.move only reorders), so this
rebuilds the tab pane by pane with `herdr pane move`, keeping splits and ratios.
Usage: move-tab.py [TAB_ID]. Defaults to $HERDR_ACTIVE_TAB_ID.
"""

import json
import os
import subprocess
import sys

HERDR = os.environ.get("HERDR_BIN_PATH", "herdr")
# Popups start with a minimal PATH that lacks Homebrew, where fzf lives.
os.environ["PATH"] = "/opt/homebrew/bin:" + os.environ.get("PATH", "")
NEW_WORKSPACE = "+ new workspace"


class Herdr:
    def run(self, *args):
        out = subprocess.run([HERDR, *args], check=True, capture_output=True, text=True)
        return json.loads(out.stdout)["result"]

    def workspaces(self):
        return self.run("workspace", "list")["workspaces"]

    def tab(self, tab_id):
        return self.run("tab", "get", tab_id)["tab"]

    def tab_panes(self, tab_id):
        panes = self.run("pane", "list")["panes"]
        return [p["pane_id"] for p in panes if p["tab_id"] == tab_id]

    def layout(self, pane_id):
        return self.run("pane", "layout", "--pane", pane_id)["layout"]

    def move(self, pane_id, *args):
        return self.run("pane", "move", pane_id, *args, "--no-focus")["move_result"]


class TabLayout:
    """Split tree of one tab, recovered from the flat pane and split rects."""

    def __init__(self, layout):
        self.panes = layout["panes"]
        self.focused = layout["focused_pane_id"]
        # Parents cover their children, so descending area visits parents first.
        self.splits = sorted(
            layout["splits"],
            key=lambda s: s["rect"]["width"] * s["rect"]["height"],
            reverse=True,
        )
        area = layout["area"]
        self.first = self.pane_at(area["x"], area["y"], area)

    def pane_at(self, x, y, within, exclude=None):
        """Pane in `within` whose top-left corner is closest to (x, y)."""

        def inside(r):
            return (
                within["x"] <= r["x"] < within["x"] + within["width"]
                and within["y"] <= r["y"] < within["y"] + within["height"]
            )

        candidates = [p for p in self.panes if inside(p["rect"]) and p["pane_id"] != exclude]
        best = min(candidates, key=lambda p: abs(p["rect"]["x"] - x) + abs(p["rect"]["y"] - y))
        return best["pane_id"]

    def steps(self):
        """(pane, target, direction, ratio) moves that rebuild the tree in order."""
        for split in self.splits:
            r = split["rect"]
            a = self.pane_at(r["x"], r["y"], r)
            if split["direction"] == "right":
                bx, by = r["x"] + split["ratio"] * r["width"], r["y"]
            else:
                bx, by = r["x"], r["y"] + split["ratio"] * r["height"]
            b = self.pane_at(bx, by, r, exclude=a)
            yield b, a, split["direction"], split["ratio"]


def pick_workspace(herdr, current_ws):
    others = [w for w in herdr.workspaces() if w["workspace_id"] != current_ws]
    lines = [f"{w['workspace_id']}\t{w['label']}" for w in others] + [f"new\t{NEW_WORKSPACE}"]
    out = subprocess.run(
        ["fzf", "--delimiter=\t", "--with-nth=2", "--header=move tab to workspace"],
        input="\n".join(lines),
        capture_output=True,
        text=True,
    )
    if out.returncode != 0:
        return None
    return out.stdout.strip().split("\t")[0]


def main():
    herdr = Herdr()
    tab_id = sys.argv[1] if len(sys.argv) > 1 else os.environ["HERDR_ACTIVE_TAB_ID"]
    tab = herdr.tab(tab_id)

    target = pick_workspace(herdr, tab["workspace_id"])
    if target is None:
        return

    layout = TabLayout(herdr.layout(herdr.tab_panes(tab_id)[0]))

    # Auto-named tabs show their number as the label. Only custom names move over.
    label = [] if tab["label"] == str(tab["number"]) else ["--label", tab["label"]]
    if target == "new":
        tab_label = ["--tab-label", label[1]] if label else []
        first = herdr.move(layout.first, "--new-workspace", *tab_label)
    else:
        first = herdr.move(layout.first, "--workspace", target, "--new-tab", *label)
    new_tab = first["pane"]["tab_id"]

    for pane, target_pane, direction, ratio in layout.steps():
        herdr.move(
            pane,
            "--tab", new_tab,
            "--target-pane", target_pane,
            "--split", direction,
            "--ratio", str(ratio),
        )

    herdr.run("tab", "focus", new_tab)


if __name__ == "__main__":
    main()
