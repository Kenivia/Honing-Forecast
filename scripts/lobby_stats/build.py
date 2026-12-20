# The Build tab: Ark Passive, Ark Grid, engravings, cards and stats of one class; accessories, bracelet and Paradise of
# all. Names come from the extracted game tables (scanner_setup/game_files/extract.py).
import re
import sqlite3
from html import unescape
from pathlib import Path

import pandas as pd
import plotly.express as px
import streamlit as st

ROOT = Path(__file__).resolve().parents[2]
DB = ROOT / "ignored/market/lobbies/merged.sqlite"
TABLES = ROOT / "scanner_setup/game_files/tables"
SERIES = ["#257de0", "#f47230", "#00b894", "#f2a600", "#ee7fac", "#008a17", "#6a4ce2", "#ec4647"]
TREES = ["Evolution", "Enlightenment", "Leap"]
GRADES = ["Epic", "Legendary", "Relic", "Ancient"]
KINDS = ["Sun", "Moon", "Star"]
# accessory and bracelet lines: (AddonType, stat) -> name
LINES = {(2, 6): "Vitality", (2, 11): "Main stat", (2, 15): "Crit", (2, 16): "Specialization", (2, 18): "Swiftness",
         (2, 27): "Max HP", (2, 28): "Max MP", (2, 34): "Combat HP recovery", (2, 46): "Brand power",
         (2, 49): "Attack power %", (2, 50): "Additional damage", (2, 74): "Crit rate", (2, 76): "Crit damage",
         (2, 106): "Debuff duration", (2, 124): "Attack power", (2, 151): "Weapon power", (2, 152): "Weapon power %",
         (50, 0): "Party healing", (51, 0): "Party shield", (54, 0): "Ally attack enhancement",
         (59, 16000001): "Ally damage enhancement"}
# effects whose tier is their id, not their value
TIERED = {(4, 621000000): ("Outgoing damage", "Low"), (4, 621000001): ("Outgoing damage", "Mid"),
          (4, 621000002): ("Outgoing damage", "High"), (29, 6000): ("Identity gain", "Low"),
          (29, 6001): ("Identity gain", "Mid"), (29, 6002): ("Identity gain", "High")}
TIERS = ["Low", "Mid", "High"]
ACCESSORY = {6: "Necklace", 7: "Earrings", 8: "Earrings", 9: "Rings", 10: "Rings"}


def read(table, sql):
    with sqlite3.connect(f"file:{(TABLES / f'EFTable_{table}.db').as_posix()}?mode=ro", uri=True) as c:
        return c.execute(sql).fetchall()


@st.cache_resource(show_spinner="Reading game names")
def names():
    msg = {k.lower(): unescape(re.sub(r"<[^>]+>", "", v or "")).strip()
           for k, v in read("GameMsg", "select KEY, MSG from GameMsg_English where KEY like 'tip.%'")}
    text = lambda k: msg.get((k or "").lower(), "")
    first = lambda t: {i: text(k) for i, k in read(t, f"select PrimaryKey, Name from {t} order by SecondaryKey desc")}
    items = {i: (text(k), int(g)) for i, k, g in read("Item", "select PrimaryKey, Name, Grade from Item")}
    books = [(text(r[0]), {x for x in r[1:] if x}) for r in read(
        "SeasonCardBook", "select Name, " + ", ".join(f"MemberCardId{i}" for i in range(10)) + " from SeasonCardBook")]
    gems = {i: text(n) or text(d) for i, n, d in read("ArkGridGemOption", "select PrimaryKey, Name, Desc from ArkGridGemOption")}
    ability = first("Ability")
    descs = {i: text(k).replace("\n", " ") for i, k in read("Ability", "select PrimaryKey, Desc from Ability order by SecondaryKey desc")}
    return {"item": items, "node": first("ArkPassive"), "ability": ability, "ability_desc": descs, "books": books,
            "gem": gems, "effect": lambda i: text(f"tip.desc.combateffect_{i}").replace(" {0}%", "")}


@st.cache_data(show_spinner=False)
def query(mtime, keys, sql):
    """`sql` over a temp table k of the profiles (region, name, ms) wanted."""
    c = sqlite3.connect(DB)
    c.execute("create temp table k (region text, name text, ms integer)")
    c.executemany("insert into k values (?, ?, ?)", keys.itertuples(index=False, name=None))
    return pd.read_sql(sql, c)


def show(fig, table=None, top=40):
    fig.update_layout(margin=dict(l=10, r=10, t=top, b=10), legend_title_text="")
    st.plotly_chart(fig, width="stretch")
    if table is not None:
        with st.expander("Table"):
            st.dataframe(table, hide_index=True)


def two(*figs):
    for col, f in zip(st.columns(len(figs)), figs):
        with col:
            show(f)


def ranked(df, y, total, title, color=None, order=None, top=30):
    """Horizontal bars of df.n as a share of `total`, the biggest first, stacked by `color`."""
    if df.empty:
        return st.caption(f"{title}: nothing to show")
    df = df.assign(share=df.n / total)
    keep = df.groupby(y).share.sum().nlargest(top).index
    df = df[df[y].isin(keep)]
    fig = px.bar(df, y=y, x="share", color=color, orientation="h", title=title, color_discrete_sequence=SERIES,
                 category_orders={color: order} if order else None, hover_data=["n"],
                 height=max(300, 90 + 24 * len(keep)))
    fig.update_xaxes(tickformat=".0%")
    fig.update_yaxes(categoryorder="total ascending", title="")
    fig.update_layout(legend=dict(orientation="h", yanchor="bottom", y=1.0, x=0))
    # pinned to the top: a legend of two rows would cover it
    fig.update_layout(title=dict(y=1, yref="container", yanchor="top", pad=dict(t=10)))
    show(fig, df, top=100)


def shares(df, x, color, title, order=None):
    """Grouped bars of df.n as a share within each `color`."""
    df = df.assign(share=df.n / df.groupby(color).n.transform("sum"))
    fig = px.bar(df, x=x, y="share", color=color, barmode="group", title=title, color_discrete_sequence=SERIES,
                 category_orders={x: order or sorted(df[x].unique()), color: sorted(df[color].unique())}, hover_data=["n"])
    fig.update_xaxes(title="")
    fig.update_yaxes(tickformat=".0%")
    fig.update_xaxes(type="category")
    return fig


def passive(q, n, total):
    st.subheader("Ark Passive")
    b = q("select * from k cross join build using (region, name, ms)")
    long = lambda suffix: pd.concat(b[t + suffix].value_counts().rename_axis("v").reset_index(name="n").assign(tree=name)
                                    for t, name in zip(["evo", "enl", "leap"], TREES)).sort_values("v")
    two(shares(long(""), "v", "tree", "Points"), shares(long("_karma"), "v", "tree", "Karma level"),
        shares(long("_rank"), "v", "tree", "Karma rank"))
    nodes = q("select tree, node, count(*) n, avg(level) mean_level from k cross join node using (region, name, ms) "
              "group by 1, 2")
    nodes["name"] = nodes.node.map(n["node"]).fillna(nodes.node.astype(str))
    nodes["share"] = nodes.n / total
    for col, (i, tree) in zip(st.columns(3), enumerate(TREES)):
        with col:
            d = nodes[nodes.tree == i].sort_values("share")
            fig = px.bar(d, y="name", x="share", orientation="h", title=f"{tree} nodes (share of characters)",
                         hover_data=["n", "mean_level"], color_discrete_sequence=SERIES[i:i + 1],
                         height=max(300, 90 + 24 * len(d)))
            fig.update_xaxes(tickformat=".0%")
            fig.update_yaxes(title="")
            show(fig, d[["name", "n", "share", "mean_level"]])


def grid(q, n, total):
    st.subheader("Ark Grid")
    core = q("select item, chaos, kind, grade, points, count(*) n from k cross join core using (region, name, ms) "
             "group by 1, 2, 3, 4, 5")
    core["type"] = core.chaos.map({0: "Order", 1: "Chaos"}) + " " + core.kind.map(dict(enumerate(KINDS)))
    core["grade_name"] = core.grade.map(dict(enumerate(GRADES)))
    core["core"] = core["item"].map(lambda i: n["item"].get(i, (str(i),))[0].split("Core: ")[-1])
    grades = core.groupby(["type", "grade_name"]).n.sum().reset_index()
    points = core.groupby(["type", "points"]).n.sum().reset_index()
    two(shares(grades, "grade_name", "type", "Core grade", GRADES),
        shares(points.sort_values("points"), "points", "type", "Points per core"))
    used = core.groupby(["type", "core", "grade_name"]).n.sum().reset_index()
    for side in ["Order", "Chaos"]:
        for col, kind in zip(st.columns(3), KINDS):
            with col:
                ranked(used[used.type == f"{side} {kind}"], "core", total, f"{side} {kind} cores", "grade_name", GRADES, 8)
    effects = q("select e, l, count(*) n from (select e1 e, l1 l, active from k cross join astrogem using (region, name, ms) "
                "union all select e2, l2, active from k cross join astrogem using (region, name, ms)) where active "
                "group by 1, 2")
    effects["effect"] = effects.e.map(n["gem"]).fillna(effects.e.astype(str))
    effects["level"] = effects.l.astype(str)
    ranked(effects, "effect", effects.n.sum(), "Active astrogem effects by level", "level", list("12345"))


def engravings(q, n, total):
    st.subheader("Engravings")
    e = q("select engraving, grade, step, stone, count(*) n from k cross join engraving using (region, name, ms) "
          "group by 1, 2, 3, 4")
    e["name"] = e.engraving.map(n["ability"]).fillna(e.engraving.astype(str))
    e["books"] = [{3: "Epic", 4: "Legendary"}.get(g, f"Relic +{s // 5 * 5}") for g, s in zip(e.grade, e.step)]
    e["stone_level"] = e.stone.astype(str)
    c1, c2 = st.columns(2)
    with c1:
        ranked(e.groupby(["name", "books"]).n.sum().reset_index(), "name", total, "Usage, by books read", "books",
               ["Epic", "Legendary"] + [f"Relic +{i}" for i in range(0, 25, 5)])
    with c2:
        ranked(e.groupby(["name", "stone_level"]).n.sum().reset_index(), "name", total, "Usage, by stone level",
               "stone_level", list("01234"))


def cards(q, n, total):
    st.subheader("Cards")
    c = q("select region, name, card, level from k cross join card using (region, name, ms)")
    if c.empty:
        return
    deck = c.groupby(["region", "name"]).agg(cards=("card", frozenset), awakening=("level", "sum")).reset_index()

    def set_name(cards):
        best = max(n["books"], key=lambda b: (len(cards & b[1]), -len(b[1])))
        return best[0] if len(cards & best[1]) >= 4 else "Other"

    found = {d: set_name(d) for d in deck.cards.unique()}
    deck["set"] = deck.cards.map(found)
    sets = deck.groupby(["set", "awakening"]).size().reset_index(name="n")
    sets["awakening total"] = pd.cut(sets.awakening, [-1, 11, 17, 23, 29, 99], labels=["0-11", "12-17", "18-23", "24-29", "30"]).astype(str)
    ranked(sets.groupby(["set", "awakening total"]).n.sum().reset_index(), "set", total,
           "Card sets, by total awakening of the six cards", "awakening total", ["0-11", "12-17", "18-23", "24-29", "30"], 12)


def stats(q):
    st.subheader("Stats")
    st.caption("As the server had them when looked at, buffs of the moment included.")
    b = q("select region, level, crit, spec, swift, hp, weapon_power from k cross join build using (region, name, ms)")
    combat = b.melt(value_vars=["crit", "spec", "swift"], var_name="stat").replace(
        {"stat": {"crit": "Crit", "spec": "Specialization", "swift": "Swiftness"}})
    levels = b.level.value_counts().rename_axis("level").reset_index(name="n").sort_values("level")
    levels["region"] = "characters"
    two(px.histogram(combat.fillna(0), x="value", color="stat", barmode="overlay", nbins=80,
                     color_discrete_sequence=SERIES, title="Combat stats"),
        shares(levels, "level", "region", "Combat level"))
    two(px.histogram(b, x="weapon_power", nbins=60, color_discrete_sequence=SERIES[:1], title="Weapon power"),
        px.histogram(b, x="hp", nbins=60, color_discrete_sequence=SERIES[:1], title="Max HP"))


def accessories(q, n):
    st.subheader("Accessories (all classes)")
    line = q("select slot, kind, stat, value, count(*) n from k cross join line using (region, name, ms) "
             "where slot between 6 and 10 group by 1, 2, 3, 4")
    line["slot_name"] = line.slot.map(ACCESSORY)
    total = q("select slot, count(*) n from k cross join accessory using (region, name, ms) where slot between 6 and 10 "
              "group by 1").groupby(lambda i: i).n.sum()
    worn = q("select slot, count(*) n from k cross join accessory using (region, name, ms) group by 1")
    # a line's three values are its tiers
    rank = line[["kind", "stat", "value"]].drop_duplicates().sort_values("value")
    rank["r"] = rank.groupby(["kind", "stat"]).cumcount()
    line = line.merge(rank)
    other = lambda k, s: n["effect"](s) if k == 4 else LINES.get((k, s), f"stat {s} (type {k})")
    named = [TIERED.get((k, s)) or (other(k, s) or f"effect {s}", TIERS[min(r, 2)])
             for k, s, r in zip(line.kind, line.stat, line.r)]
    line["line"], line["tier"] = [x[0] for x in named], [x[1] for x in named]
    for col, slot in zip(st.columns(3), ["Necklace", "Earrings", "Rings"]):
        with col:
            count = worn[worn.slot.map(ACCESSORY) == slot].n.sum()
            d = line[line.slot_name == slot].groupby(["line", "tier"]).n.sum().reset_index()
            ranked(d, "line", max(count, 1), f"{slot}: polish lines (share of pieces)", "tier", TIERS, 12)

    main = q("select slot, item, main, count(*) n from k cross join accessory using (region, name, ms) "
             "where slot between 6 and 10 group by 1, 2, 3")
    main["slot_name"] = main.slot.map(ACCESSORY)
    main["grade"] = main["item"].map(lambda i: {5: "Relic", 6: "Ancient"}.get(n["item"].get(i, ("", 0))[1], "Other"))
    for col, slot in zip(st.columns(3), ["Necklace", "Earrings", "Rings"]):
        with col:
            show(px.histogram(main[main.slot_name == slot], x="main", y="n", color="grade", barmode="overlay", nbins=60,
                              color_discrete_sequence=SERIES, title=f"{slot}: main stat rolls"))

    st.subheader("Bracelet (all classes)")
    br = q("select kind, stat, value, fixed, count(*) n from k cross join line using (region, name, ms) "
           "where slot = 26 group by 1, 2, 3, 4")
    count = max(worn[worn.slot == 26].n.sum(), 1)

    def effect(k, s):
        if k == 3:
            return n["ability_desc"].get(s) or n["ability"].get(s) or f"ability {s}"
        if k == 4:
            return n["effect"](s) or f"effect {s}"
        return LINES.get((k, s), f"stat {s} (type {k})")

    br["line"] = [effect(k, s) for k, s in zip(br.kind, br.stat)]
    br["how"] = br.fixed.map({1: "Fixed", 0: "Rolled"})
    ranked(br.groupby(["line", "how"]).n.sum().reset_index(), "line", count,
           "Bracelet lines (share of bracelets, top 30)", "how", ["Fixed", "Rolled"])
    rolls = br[br.kind.eq(2) & br.stat.isin([11, 15, 16, 18])]
    two(*[px.histogram(rolls[rolls.stat == s], x="value", y="n", nbins=40, color_discrete_sequence=SERIES[:1],
                       title=f"Bracelet {LINES[2, s].lower()} rolls") for s in [11, 15, 16, 18]])


def paradise(q, n):
    st.subheader("Paradise (all classes)")
    b = q("select region, orb, paradise from k cross join build using (region, name, ms)")
    orbs = b.orb.dropna().astype(int).map(lambda i: n["item"].get(i, (str(i), 0))).value_counts()
    orbs = pd.DataFrame([{"orb": name, "grade": {5: "Relic", 6: "Ancient"}.get(g, str(g)), "n": v}
                         for (name, g), v in orbs.items()])
    c1, c2 = st.columns(2)
    with c1:
        ranked(orbs, "orb", max(len(b), 1), "Orb worn", "grade")
    with c2:
        show(px.histogram(b[b.paradise > 0], x="paradise", color="region", barmode="overlay", nbins=60,
                          color_discrete_sequence=SERIES, title="Paradise score (above 0)"))


# a fragment: picking a class reruns this tab only, not the whole page
@st.fragment
def build_tab(latest, mtime):
    if not (TABLES / "EFTable_ArkPassive.db").exists():
        return st.warning("Game tables missing: run python scanner_setup/game_files/extract.py")
    if latest.empty:
        return st.caption("No characters with these filters.")
    n = names()
    keys = lambda df: df[["region", "name", "ms"]].reset_index(drop=True)
    every = lambda sql: query(mtime, keys(latest), sql)
    counts = latest.dropna(subset="class").class_name.value_counts()
    cls = st.selectbox("Class", sorted(counts.index), index=sorted(counts.index).index(counts.index[0]),
                       help="For Ark Passive, Ark Grid, engravings, cards and stats.")
    mine = latest[latest.class_name == cls]
    one = lambda sql: query(mtime, keys(mine), sql)
    total = len(mine)
    st.caption(f"{total:,} {cls} characters, each at its latest profile.")
    passive(one, n, total)
    grid(one, n, total)
    engravings(one, n, total)
    cards(one, n, total)
    stats(one)
    accessories(every, n)
    paradise(every, n)
