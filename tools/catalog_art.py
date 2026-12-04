# -*- coding: utf-8 -*-
"""Hand written SVG art set in one Valkyr style: night blue ground, violet and cyan accents, a winged V mark.
Every file carries its own light and dark rules (prefers-color-scheme), so it reads on both GitHub themes.
No third party logos: platform icons are generic glyphs. Output: docs/art/{icons,categories,headers}."""
import html
import os

OUT = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "docs", "art")

STYLE_ICON = """<style>
.s{fill:none;stroke:#4c3fd1;stroke-width:1.8;stroke-linecap:round;stroke-linejoin:round}
.a{fill:none;stroke:#0e8fa8;stroke-width:1.8;stroke-linecap:round;stroke-linejoin:round}
.f{fill:#4c3fd1;stroke:none}
@media (prefers-color-scheme: dark){.s{stroke:#a99cff}.a{stroke:#53d6ee}.f{fill:#a99cff}}
</style>"""

# 24x24 glyphs. s = main stroke, a = accent stroke.
ICONS = {
    # steps
    "step-download": '<path class="s" d="M12 3v11m0 0l-4-4m4 4l4-4"/><path class="a" d="M4 17v3h16v-3"/>',
    "step-install": '<path class="s" d="M4 8l8-4 8 4v8l-8 4-8-4z"/><path class="a" d="M4 8l8 4 8-4M12 12v8"/>',
    "step-config": '<path class="s" d="M4 7h10M18 7h2M4 17h2M10 17h10"/><circle class="a" cx="16" cy="7" r="2"/><circle class="a" cx="8" cy="17" r="2"/>',
    "step-verify": '<circle class="s" cx="12" cy="12" r="8"/><path class="a" d="M8 12.5l3 3 5-6"/>',
    "step-restart": '<path class="s" d="M19 8a8 8 0 1 0 1 5"/><path class="a" d="M20 3v5h-5"/>',
    # events
    "event-join": '<circle class="s" cx="10" cy="8" r="3.5"/><path class="s" d="M3.5 20c.5-4 3-6 6.5-6s6 2 6.5 6"/><path class="a" d="M18 8v6m-3-3h6"/>',
    "event-move": '<path class="s" d="M3 17l5-5 4 3 8-9"/><path class="a" d="M15 6h5v5"/>',
    "event-shot": '<circle class="s" cx="12" cy="12" r="7"/><circle class="a" cx="12" cy="12" r="2"/><path class="s" d="M12 2v4M12 18v4M2 12h4M18 12h4"/>',
    "event-kill": '<path class="s" d="M12 3c4 0 7 3 7 7 0 2-1 3-2 4v3h-3v2h-4v-2H7v-3c-1-1-2-2-2-4 0-4 3-7 7-7z"/><path class="a" d="M9 10h.01M15 10h.01"/>',
    "event-economy": '<ellipse class="s" cx="12" cy="7" rx="7" ry="3"/><path class="s" d="M5 7v5c0 1.7 3 3 7 3s7-1.3 7-3V7"/><path class="a" d="M5 12v5c0 1.7 3 3 7 3s7-1.3 7-3v-5"/>',
    "event-chat": '<path class="s" d="M4 5h16v11H9l-5 4z"/><path class="a" d="M8 9h8M8 12h5"/>',
    "event-ping": '<path class="s" d="M3 9a14 14 0 0 1 18 0M6 13a9 9 0 0 1 12 0"/><circle class="a" cx="12" cy="17" r="1.6"/>',
    "event-firewall": '<path class="s" d="M12 3l8 3v6c0 5-3.5 8-8 9-4.5-1-8-4-8-9V6z"/><path class="a" d="M4 12h16M12 3v18"/>',
    "event-honeypot": '<path class="s" d="M6 10h12l-1 9H7z"/><path class="s" d="M5 10c0-2 3-3 7-3s7 1 7 3"/><path class="a" d="M10 5c0-1 1-2 2-2s2 1 2 2"/>',
    "event-rp_economy": '<circle class="s" cx="9" cy="9" r="5"/><path class="a" d="M14 12a5 5 0 1 1 5 5M9 7v4m-1.5-3.5h2.5"/>',
    "event-state": '<path class="s" d="M12 3v4m0 10v4M3 12h4m10 0h4"/><circle class="a" cx="12" cy="12" r="4"/>',
    "event-entities": '<path class="s" d="M12 3l8 4.5v9L12 21l-8-4.5v-9z"/><path class="a" d="M4 7.5l8 4.5 8-4.5M12 12v9"/>',
    "event-txadmin": '<rect class="s" x="4" y="4" width="16" height="16" rx="3"/><path class="a" d="M8 9l3 3-3 3M13 15h3"/>',
    "event-discord": '<path class="s" d="M5 7c2-1.5 4-2 7-2s5 .5 7 2c1 3 1.5 6 1 9-2 1.5-4 2-5 2l-1-2c-2 .4-4 .4-6 0l-1 2c-1 0-3-.5-5-2-.5-3 0-6 1-9z"/><path class="a" d="M9 12h.01M15 12h.01"/>',
    "event-roster": '<rect class="s" x="5" y="3" width="14" height="18" rx="2"/><path class="a" d="M9 8h6M9 12h6M9 16h3"/>',
    # verdict actions
    "action-log": '<path class="s" d="M6 3h9l4 4v14H6z"/><path class="a" d="M9 11h7M9 15h7M15 3v4h4"/>',
    "action-review": '<circle class="s" cx="11" cy="11" r="6"/><path class="a" d="M16 16l5 5"/>',
    "action-shadow_queue": '<circle class="s" cx="12" cy="12" r="8" stroke-dasharray="3 3"/><path class="a" d="M8 12h8M12 8v8" opacity=".5"/>',
    "action-kick": '<path class="s" d="M9 4H5v16h4"/><path class="a" d="M11 12h9m-3-4l4 4-4 4"/>',
    "action-restrict": '<circle class="s" cx="12" cy="13" r="7"/><path class="a" d="M12 9v4l3 2M9 3h6"/>',
    "action-ban": '<circle class="s" cx="12" cy="12" r="8"/><path class="a" d="M6.5 6.5l11 11"/>',
    # platform glyphs (generic, not logos)
    "platform-lua": '<circle class="s" cx="12" cy="12" r="8"/><circle class="a" cx="17" cy="7" r="2.2"/>',
    "platform-js": '<rect class="s" x="3" y="3" width="18" height="18" rx="3"/><path class="a" d="M10 8v6a2 2 0 0 1-2 2M14 9h4M14 13h4"/>',
    "platform-python": '<path class="s" d="M12 3c-4 0-4 2-4 3v3h8V6c0-1 0-3-4-3zM12 21c4 0 4-2 4-3v-3H8v3c0 1 0 3 4 3z"/><path class="a" d="M8 9H5v6h3M16 15h3V9h-3"/>',
    "platform-rust": '<circle class="s" cx="12" cy="12" r="6"/><path class="a" d="M12 2v3M12 19v3M2 12h3M19 12h3M5 5l2 2M17 17l2 2M19 5l-2 2M7 17l-2 2"/>',
    "platform-csharp": '<path class="s" d="M12 3l8 4.5v9L12 21l-8-4.5v-9z"/><path class="a" d="M14 9.500a3.500 3.500 0 1 0 0 5"/>',
    "platform-java": '<path class="s" d="M6 11h10v4a4 4 0 0 1-4 4h-2a4 4 0 0 1-4-4z"/><path class="a" d="M16 12h2a2 2 0 0 1 0 4h-2M9 8c0-1.500 1.500-1.500 1.500-3M13 8c0-1.500 1.500-1.500 1.500-3"/>',
    "platform-pawn": '<path class="s" d="M5 20h14M8 20l1-8a3 3 0 1 1 6 0l1 8"/><circle class="a" cx="12" cy="6" r="2.500"/>',
    "platform-sqf": '<path class="s" d="M4 19h16"/><path class="a" d="M6 16l3-8 3 5 3-9 3 12"/>',
    "platform-enforce": '<path class="s" d="M4 4h10l6 6v10H4z"/><path class="a" d="M14 4v6h6M8 14h8M8 17h5"/>',
    "platform-gd": '<rect class="s" x="4" y="5" width="16" height="12" rx="2"/><path class="a" d="M8 21h8M12 17v4"/>',
    "platform-php": '<ellipse class="s" cx="12" cy="12" rx="9" ry="6"/><path class="a" d="M8 15V9h2a1.500 1.500 0 0 1 0 3H8M14 15V9m3 6V9"/>',
    "platform-cpp": '<path class="s" d="M12 3l8 4.500v9L12 21l-8-4.500v-9z"/><path class="a" d="M9 12h6M12 9v6"/>',
    "platform-go": '<path class="s" d="M3 9h6M2 13h8M4 17h5"/><circle class="a" cx="16" cy="12" r="5"/>',
    "platform-http": '<circle class="s" cx="12" cy="12" r="9"/><path class="a" d="M3 12h18M12 3c3 3 3 15 0 18M12 3c-3 3-3 15 0 18"/>',
    # categories
    "cat-engine": '<path class="s" d="M12 3l8 4.500v9L12 21l-8-4.500v-9z"/><path class="a" d="M12 12l8-4.500M12 12v9M12 12L4 7.500"/>',
    "cat-sdk": '<path class="s" d="M9 4c-3 0-3 2-3 4s0 3-2 4c2 1 2 2 2 4s0 4 3 4"/><path class="a" d="M15 4c3 0 3 2 3 4s0 3 2 4c-2 1-2 2-2 4s0 4-3 4"/>',
    "cat-source": '<circle class="s" cx="12" cy="12" r="8"/><path class="a" d="M12 4v5M12 15v5M4 12h5M15 12h5"/>',
    "cat-minecraft": '<path class="s" d="M4 8l8-4 8 4v8l-8 4-8-4z"/><path class="a" d="M8 10h2v2H8zM14 10h2v2h-2zM10 15h4"/>',
    "cat-survival": '<path class="s" d="M12 3l5 8h-3l4 6H6l4-6H7z"/><path class="a" d="M12 17v4"/>',
    "cat-roleplay": '<path class="s" d="M4 20V9l4-2v13M10 20V5l5-2v17M17 20v-9l3 1v8"/><path class="a" d="M3 20h18"/>',
    "cat-league": '<path class="s" d="M8 4h8v5a4 4 0 0 1-8 0z"/><path class="a" d="M8 6H5v2a3 3 0 0 0 3 3M16 6h3v2a3 3 0 0 1-3 3M12 13v4M8 20h8"/>',
    "cat-custom": '<path class="s" d="M12 3v18M3 12h18"/><circle class="a" cx="12" cy="12" r="5"/>',
}

CAT = {  # accent hue per category for header art: (light a, dark a)
    "engine": ("#4c3fd1", "#a99cff"), "sdk": ("#0e8fa8", "#53d6ee"), "source": ("#c2410c", "#fb923c"),
    "minecraft": ("#15803d", "#4ade80"), "survival": ("#a16207", "#facc15"), "roleplay": ("#be185d", "#f472b6"),
    "league": ("#1d4ed8", "#60a5fa"), "custom": ("#4c3fd1", "#a99cff"),
}

SCENES = {
    "engine": '<g class="g"><path d="M880 150l70-40 70 40v80l-70 40-70-40z"/><path d="M880 150l70 40 70-40M950 190v80"/><path d="M1060 210h60M1090 180v60" class="d"/></g>',
    "sdk": '<g class="g"><path d="M900 110c-40 0-40 20-40 50s0 40-20 50c20 10 20 20 20 50s0 50 40 50"/><path d="M1020 110c40 0 40 20 40 50s0 40 20 50c-20 10-20 20-20 50s0 50-40 50"/><path d="M960 250l30-80" class="d"/></g>',
    "source": '<g class="g"><circle cx="980" cy="190" r="70"/><circle cx="980" cy="190" r="12" class="d"/><path d="M980 100v50M980 230v50M890 190h50M1020 190h50"/></g>',
    "minecraft": '<g class="g"><path d="M880 230h60v-60h60v-60h60v60h60v60z"/><path d="M880 230v40h240v-40M940 170v60M1000 110v60M1060 170v60" class="d"/></g>',
    "survival": '<g class="g"><path d="M980 100l50 80h-30l40 60h-120l40-60h-30z"/><path d="M980 240v40"/><path d="M880 280h200" class="d"/><path d="M1090 250c10-20 25-20 20-50 25 15 30 40 15 50z" class="d"/></g>',
    "roleplay": '<g class="g"><path d="M860 270V160l40-20v130M910 270V120l50-20v170M970 270V170l50 20v80M1030 270V150l40 10v110"/><path d="M850 270h240" class="d"/><circle cx="1110" cy="120" r="14" class="d"/></g>',
    "league": '<g class="g"><path d="M930 110h100v60a50 50 0 0 1-100 0z"/><path d="M930 130h-35v25a35 35 0 0 0 35 35M1030 130h35v25a35 35 0 0 1-35 35M980 220v35M940 275h80" /><path d="M900 275h160" class="d"/></g>',
    "custom": '<g class="g"><circle cx="980" cy="190" r="70"/><path d="M980 100v180M890 190h180" class="d"/><circle cx="980" cy="190" r="26" class="d"/></g>',
}

WING = ('<g class="m"><path d="M60 120l40 90 40-90h-18l-22 52-22-52z"/>'
        '<path d="M44 108c20 2 32 8 44 22M156 108c-20 2-32 8-44 22" class="w"/>'
        '<path d="M30 124c18 3 28 10 38 24M170 124c-18 3-28 10-38 24" class="w"/></g>')


def esc(s):
    return html.escape(s, quote=True)


def icon_svg(name, body):
    return ('<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" width="24" height="24" role="img" aria-label="%s">%s%s</svg>\n'
            % (esc(name), STYLE_ICON, body.strip()))


def header_svg(title, subtitle, cat, chips, big=False):
    la, da = CAT.get(cat, CAT["custom"])
    chip_x, chip_svg = 60, []
    for c in chips[:4]:
        w = 28 + 9 * len(c)
        chip_svg.append('<g transform="translate(%d 214)"><rect class="chip" width="%d" height="30" rx="15"/>'
                        '<text class="ct" x="%d" y="20" text-anchor="middle">%s</text></g>' % (chip_x, w, w // 2, esc(c)))
        chip_x += w + 12
    size = 50 if len(title) < 22 else 38 if len(title) < 34 else 30
    return ('<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 1200 300" width="1200" height="300" role="img" aria-label="%s">'
            '<style>'
            '.bg0{stop-color:#f4f2ff}.bg1{stop-color:#e3f6fb}.t{fill:#17143f;font:700 %dpx -apple-system,Segoe UI,Helvetica,Arial,sans-serif}'
            '.st{fill:#4a4875;font:400 22px -apple-system,Segoe UI,Helvetica,Arial,sans-serif}.ct{fill:#17143f;font:600 14px -apple-system,Segoe UI,Helvetica,Arial,sans-serif}'
            '.chip{fill:#ffffff;stroke:%s;stroke-width:1.5}.m{fill:#4c3fd1}.w{fill:none;stroke:#0e8fa8;stroke-width:5;stroke-linecap:round}'
            '.g path,.g circle{fill:none;stroke:%s;stroke-width:5;stroke-linecap:round;stroke-linejoin:round}.g .d{stroke:#0e8fa8}.g{opacity:.9}'
            '.ln{stroke:%s;stroke-width:3;opacity:.35}'
            '@media (prefers-color-scheme: dark){.bg0{stop-color:#0b0e24}.bg1{stop-color:#161a45}.t{fill:#f1f0ff}.st{fill:#b7b5e0}.ct{fill:#f1f0ff}'
            '.chip{fill:#1a1d4d;stroke:%s}.m{fill:#a99cff}.w{stroke:#53d6ee}.g path,.g circle{stroke:%s}.g .d{stroke:#53d6ee}.ln{stroke:%s}}'
            '</style>'
            '<defs><linearGradient id="bg" x1="0" y1="0" x2="1" y2="1"><stop class="bg0" offset="0"/><stop class="bg1" offset="1"/></linearGradient></defs>'
            '<rect width="1200" height="300" rx="18" fill="url(#bg)"/>'
            '<path class="ln" d="M0 270h1200M0 40h1200" />'
            '%s%s'
            '<text class="t" x="230" y="128">%s</text><text class="st" x="230" y="172">%s</text>%s'
            '</svg>\n') % (esc(title), size, la, la, la, da, da, da, WING, SCENES.get(cat, SCENES["custom"]),
                           esc(title), esc(subtitle), "".join(chip_svg))


def write(path, text):
    os.makedirs(os.path.dirname(path), exist_ok=True)
    with open(path, "w", encoding="ascii", newline="\n") as f:
        f.write(text)


def build_icons():
    for name, body in ICONS.items():
        write(os.path.join(OUT, "icons", name + ".svg"), icon_svg(name, body))
    return sorted(ICONS)


def build_categories(cats):
    for cat, (title, sub) in cats.items():
        write(os.path.join(OUT, "categories", cat + ".svg"), header_svg(title, sub, cat, ["Valkyr", "server side"]))


if __name__ == "__main__":
    print(len(build_icons()), "icons")
