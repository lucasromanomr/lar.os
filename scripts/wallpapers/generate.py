#!/usr/bin/env python3
"""Generates LarOS's own abstract wallpapers as small SVG files, each in a light and a dark
version (web/public/wallpapers/<id>-light.svg and <id>-dark.svg).

The art is original to LarOS and made only of gradients and curves, so the files stay a few
KB, scale to any screen and need no credit. Run from the repository root:

    python3 scripts/wallpapers/generate.py
"""
import math
import random
from pathlib import Path

OUT = Path("web/public/wallpapers")
W, H = 1600, 1000


def svg(defs: str, body: str) -> str:
    return (
        f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {W} {H}" preserveAspectRatio="xMidYMid slice">'
        f"<defs>{defs}</defs>{body}</svg>\n"
    )


def blob_field(seed: int, base: str, colors: list[str], count: int = 8, opacity: float = 0.85) -> str:
    """Soft overlapping colour pools: a mesh-gradient look from radial gradients only."""
    rnd = random.Random(seed)
    defs, body = [], [f'<rect width="{W}" height="{H}" fill="{base}"/>']
    for i in range(count):
        color = colors[i % len(colors)]
        cx, cy = rnd.uniform(-100, W + 100), rnd.uniform(-100, H + 100)
        r = rnd.uniform(620, 1100)
        defs.append(
            f'<radialGradient id="b{i}" gradientUnits="userSpaceOnUse" cx="{cx:.0f}" cy="{cy:.0f}" r="{r:.0f}">'
            f'<stop offset="0" stop-color="{color}" stop-opacity="{opacity}"/>'
            f'<stop offset="0.55" stop-color="{color}" stop-opacity="{opacity * 0.35:.2f}"/>'
            f'<stop offset="1" stop-color="{color}" stop-opacity="0"/></radialGradient>'
        )
        body.append(f'<rect width="{W}" height="{H}" fill="url(#b{i})"/>')
    return svg("".join(defs), "".join(body))


def wave_path(y: float, amp: float, freq: float, phase: float) -> str:
    pts = [f"M0 {H}"]
    for x in range(0, W + 41, 40):
        pts.append(f"L{x} {y + amp * math.sin(freq * x / W * 2 * math.pi + phase) + amp * 0.35 * math.sin(2.3 * freq * x / W * 2 * math.pi + phase * 1.7):.1f}")
    pts.append(f"L{W} {H}Z")
    return " ".join(pts)


def waves(sky: tuple[str, str], layers: list[tuple[str, str]], glow: str | None = None) -> str:
    """A sky gradient with layered waves, each a two-colour vertical gradient."""
    defs = [f'<linearGradient id="sky" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="{sky[0]}"/><stop offset="1" stop-color="{sky[1]}"/></linearGradient>']
    body = [f'<rect width="{W}" height="{H}" fill="url(#sky)"/>']
    if glow:
        defs.append(f'<radialGradient id="glow" gradientUnits="userSpaceOnUse" cx="1150" cy="330" r="620"><stop offset="0" stop-color="{glow}" stop-opacity="0.75"/><stop offset="1" stop-color="{glow}" stop-opacity="0"/></radialGradient>')
        body.append(f'<rect width="{W}" height="{H}" fill="url(#glow)"/>')
    n = len(layers)
    for i, (top, bottom) in enumerate(layers):
        defs.append(f'<linearGradient id="w{i}" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="{top}"/><stop offset="1" stop-color="{bottom}"/></linearGradient>')
        y = 420 + i * (480 / n)
        body.append(f'<path d="{wave_path(y, 70 - i * 8, 0.8 + i * 0.25, i * 1.3)}" fill="url(#w{i})"/>')
    return svg("".join(defs), "".join(body))


def bands(colors: list[str], base: str) -> str:
    """Wide diagonal ribbons of soft colour, like light through a prism."""
    defs, body = [], [f'<rect width="{W}" height="{H}" fill="{base}"/>']
    for i, color in enumerate(colors):
        defs.append(f'<linearGradient id="r{i}" x1="0" y1="0" x2="1" y2="0"><stop offset="0" stop-color="{color}" stop-opacity="0"/><stop offset="0.5" stop-color="{color}" stop-opacity="0.62"/><stop offset="1" stop-color="{color}" stop-opacity="0"/></linearGradient>')
        x = -500 + i * 330
        body.append(f'<path d="M{x} {H + 200} C{x + 300} {H * 0.6} {x + 500} {H * 0.4} {x + 900} -200 L{x + 1500} -200 C{x + 1100} {H * 0.4} {x + 900} {H * 0.6} {x + 600} {H + 200}Z" fill="url(#r{i})"/>')
    return svg("".join(defs), "".join(body))


WALLPAPERS = {
    "mesh-aurora": (
        lambda: blob_field(1, "#eef2ff", ["#9db8ff", "#e6a8ff", "#ffc6d9", "#a8f0ff"]),
        lambda: blob_field(1, "#0c0f24", ["#3046c9", "#8a2fc9", "#c2317a", "#127a9e"], opacity=0.7),
    ),
    "mesh-lagoon": (
        lambda: blob_field(7, "#ecfbf6", ["#7fe3c9", "#9fd2ff", "#d8f59a", "#5cc7d6"]),
        lambda: blob_field(7, "#071a1c", ["#0f7a6a", "#1458a8", "#3f8f2c", "#0b6f86"], opacity=0.7),
    ),
    "mesh-peach": (
        lambda: blob_field(12, "#fff4ec", ["#ffb38a", "#ff8fa3", "#ffd77a", "#f9a8ff"]),
        lambda: blob_field(12, "#1c0d12", ["#b8482a", "#a3244a", "#a8731a", "#7a2f9e"], opacity=0.7),
    ),
    "mesh-violet": (
        lambda: blob_field(21, "#f4efff", ["#b79cff", "#8fb0ff", "#ffb3e6", "#c7a3ff"]),
        lambda: blob_field(21, "#120a24", ["#5a2fc9", "#2a4fc9", "#a32f8f", "#3b1f8f"], opacity=0.75),
    ),
    "waves-sunrise": (
        lambda: waves(("#ffd9b8", "#ffb6a3"), [("#ff9a7a", "#ff7a8a"), ("#ff7a9e", "#d9628f"), ("#c95f9e", "#8f4f9e"), ("#7a4f9e", "#4f3f8f")], glow="#fff3d6"),
        lambda: waves(("#1a1033", "#3a1a4a"), [("#5a2a6e", "#40205e"), ("#3f1f5e", "#2a1648"), ("#2a1648", "#1c1036"), ("#170d2c", "#0e0820")], glow="#ff8a5c"),
    ),
    "waves-ocean": (
        lambda: waves(("#dff3ff", "#b8e2ff"), [("#7cc8f0", "#4fa8e0"), ("#3f8fd6", "#2f74c2"), ("#2a5fb0", "#22489a"), ("#1c3a85", "#152c6e")], glow="#ffffff"),
        lambda: waves(("#06142a", "#0b2244"), [("#0f3566", "#0b2a55"), ("#0a2448", "#081c3a"), ("#07182f", "#051224"), ("#040d1c", "#020814")], glow="#3aa0ff"),
    ),
    "waves-hills": (
        lambda: waves(("#e6f6ff", "#fff1d6"), [("#bfe39a", "#9fd27a"), ("#86c46a", "#6aad58"), ("#4f9a4a", "#3f823f"), ("#2f6a36", "#24552c")], glow="#fff7cc"),
        lambda: waves(("#0b1424", "#16243a"), [("#1f3a32", "#18302a"), ("#152a24", "#10221d"), ("#0e1d19", "#0a1613"), ("#07110e", "#040b09")], glow="#a8c8ff"),
    ),
    "prism": (
        lambda: bands(["#ffb0c8", "#b0c8ff", "#b0ffe6", "#ffe0a0", "#d8b0ff"], "#fbf8ff"),
        lambda: bands(["#c2185b", "#3949ab", "#00897b", "#f57c00", "#7b1fa2"], "#0d0b16"),
    ),
}


def main() -> None:
    for name, (light, dark) in WALLPAPERS.items():
        (OUT / f"{name}-light.svg").write_text(light())
        (OUT / f"{name}-dark.svg").write_text(dark())
        print(name)


if __name__ == "__main__":
    main()
