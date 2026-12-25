# Lobby monitor stats over ignored/market/lobbies/merged.sqlite: pnpm lobby-stats (pulls and merges first)
import json
import sqlite3
import urllib.request
from pathlib import Path

import pandas as pd
import plotly.express as px
import streamlit as st

from build import build_tab, names
from honing import honing_fig

DB = Path(__file__).resolve().parents[2] / "ignored/market/lobbies/merged.sqlite"
RAIDS = {130100: "Serca", 130200: "Belgardin", 100400: "Kazeros Act 3", 100500: "Kazeros Act 4",
         100600: "Kazeros Final Day", 60800: "Horizon Cathedral"}
# lobby difficulty (PartyMatchingCategoryUniverse.TargetLevel); the abyssal dungeon names its levels 1-3
DIFFS = {0: "Normal", 1: "Hard", 2: "Nightmare", 5: "Extreme"}
# weapon Item.Category -> class (from the items' For<Class> flags)
CLASSES = {10101: "Berserker", 10102: "Destroyer", 10103: "Gunlancer", 10104: "Sharpshooter", 10105: "Deadeye",
           10106: "Artillerist", 10107: "Deathblade", 10111: "Summoner", 10112: "Bard", 10113: "Scrapper",
           10114: "Soulfist", 10115: "Wardancer", 10116: "Arcanist", 10119: "Machinist", 10120: "Glaivier",
           10122: "Shadowhunter", 10123: "Paladin", 10124: "Reaper", 10125: "Gunslinger", 10126: "Striker",
           10127: "Sorceress", 10128: "Artist", 10129: "Aeromancer", 10130: "Slayer", 10131: "Souleater",
           10132: "Breaker", 10133: "Wildsoul", 10134: "Valkyrie", 10135: "Guardian Knight", 10136: "Dimensionalist"}
# the same classes by their internal names, as lostark.bible keys them
BIBLE_CLASS = {10101: "berserker", 10102: "destroyer", 10103: "warlord", 10104: "hawk_eye", 10105: "devil_hunter",
               10106: "blaster", 10107: "blade", 10111: "summoner", 10112: "bard", 10113: "infighter",
               10114: "force_master", 10115: "battle_master", 10116: "arcana", 10119: "scouter", 10120: "lance_master",
               10122: "demonic", 10123: "holyknight", 10124: "reaper", 10125: "devil_hunter_female",
               10126: "battle_master_male", 10127: "elemental_master", 10128: "yinyangshi", 10129: "weather_artist",
               10130: "berserker_female", 10131: "soul_eater", 10132: "infighter_male", 10133: "alchemist",
               10134: "holyknight_female", 10135: "dragon_knight", 10136: "dimension_master"}
# classes that can play support (Bard, Paladin, Artist, Valkyrie); we cannot tell the spec
SUPPORTS = {10112, 10123, 10128, 10134}
BIBLE_URL = "https://lostark.bible/stats/generic"
# supportBalance bands as lostark.bible names them
BIBLE_BANDS = {"1640-1670": "Behemoth", "1660-1680": "Aegir NM", "1670-1690": "Brelshaza NM",
               "1680-1700": "Aegir HM, Mordum NM", "1690-1730": "Brelshaza HM", "1700-9999": "Mordum HM",
               "1700-1720": "Armoche NM", "1710-1730": "Kazeros NM, Serca NM", "1720-9999": "Armoche HM",
               "1730-1740": "Serca HM", "1730-9999": "Kazeros HM", "1740-9999": "Serca Nightmare"}
BIBLE_REGION = {"NAE": "NA", "EUC": "CE"}

SLOTS = {0: "Weapon", 1: "Head", 2: "Chest", 3: "Pants", 4: "Gloves", 5: "Shoulders", 34: "Vambrace"}
# reference dataviz palette, fixed order
SERIES = ["#257de0", "#f47230", "#00b894", "#f2a600", "#ee7fac", "#008a17", "#6a4ce2", "#ec4647"]
REGION = {"NAE": SERIES[0], "EUC": SERIES[1]}
SOURCE = {"ours": SERIES[2], "lostark.bible": SERIES[6], "lostark.bible (by engraving)": SERIES[3]}
# the daily reset (10:00 UTC); weekly maintenance ends around it
RESET = pd.Timedelta(hours=10)
# a round ends when the region changes or nothing is seen for this long (quiet turns still list every ~5 min)
ROUND_GAP = pd.Timedelta(minutes=15)
KEY = ["region", "name", "ms"]


@st.cache_data
def load(mtime):
    c = sqlite3.connect(DB)
    d = {t: pd.read_sql(f"select * from {t}", c) for t in ["seen", "piece", "gem", "stone", "file"]}
    # roster ids as text: with nulls pandas makes them float64, which merges nearby ids
    d["profile"] = pd.read_sql("select region, machine, ms, name, ilvl, cp, class, cast(roster as text) as roster "
                               "from profile", c)
    for t in ["seen", "profile"]:
        d[t]["time"] = pd.to_datetime(d[t].ms, unit="ms", utc=True)
    d["seen"]["raid"] = d["seen"].content.map(RAIDS).fillna("other")
    d["profile"]["class_name"] = d["profile"]["class"].map(CLASSES).fillna(d["profile"]["class"].astype(str))
    return d


@st.cache_data(ttl=3600, show_spinner="Fetching lostark.bible")
def bible():
    # the page's SvelteKit data (devalue: a flat array, values are indices into it)
    req = urllib.request.Request(BIBLE_URL + "/__data.json", headers={"user-agent": "Mozilla/5.0"})
    d = json.load(urllib.request.urlopen(req, timeout=20))["nodes"][2]["data"]

    def res(i):
        v = d[i]
        if isinstance(v, dict):
            return {k: res(x) for k, x in v.items()}
        if isinstance(v, list):
            return v[1] if v and v[0] == "Date" else [res(x) for x in v]
        return v

    return res(0)["generic"]


st.set_page_config(page_title="Lobby stats", layout="wide")
if not DB.exists():
    st.error(f"{DB} missing: run pnpm lobby-stats")
    st.stop()
d = load(DB.stat().st_mtime)
seen_all, prof_all = d["seen"], d["profile"]

st.sidebar.header("Filters")
regions = st.sidebar.multiselect("Region", sorted(seen_all.region.unique()), sorted(seen_all.region.unique()))
lo, hi = seen_all.time.min().date(), seen_all.time.max().date()
days = st.sidebar.date_input("Days (UTC)", (lo, hi), min_value=lo, max_value=hi)
days = days if len(days) == 2 else (days[0], days[0])
min_ilvl = st.sidebar.number_input("Min item level (population, gear, gems)", 0, 2000, 0, 10)
in_days = lambda t: (t.dt.date >= days[0]) & (t.dt.date <= days[1])
seen = seen_all[seen_all.region.isin(regions) & in_days(seen_all.time)]
prof = prof_all[prof_all.region.isin(regions) & in_days(prof_all.time)]

# latest successful profile per character; gear/gems/stone are that profile's
latest = prof[prof.ilvl.notna()].sort_values("ms").groupby(["region", "name"]).tail(1)
latest = latest[latest.ilvl >= min_ilvl]
piece = d["piece"].merge(latest[KEY + ["ilvl"]], on=KEY)
gem = d["gem"].merge(latest[KEY + ["ilvl"]], on=KEY)
stone = d["stone"].merge(latest[KEY], on=KEY)
piece["slot_name"] = piece.slot.map(SLOTS)


def chart(fig, table=None, top=40):
    fig.update_layout(margin=dict(l=10, r=10, t=top, b=10), legend_title_text="")
    st.plotly_chart(fig, width="stretch")
    if table is not None:
        with st.expander("Table"):
            st.dataframe(table, hide_index=True)


def diff_name(content, lv):
    if pd.isna(lv):
        return "unknown"
    return f"Level {int(lv) + 1}" if content == 60800 else DIFFS.get(int(lv), f"level {int(lv)}")


def with_diff(df):
    return df.assign(diff=[diff_name(c, v) for c, v in zip(df.content, df.difficulty)])


def two(*figs):
    for col, f in zip(st.columns(len(figs)), figs):
        with col:
            if isinstance(f, tuple):
                chart(*f)
            else:
                chart(f)


st.title("Find Party lobby monitor")
st.caption(f"{len(d['file'])} uploads merged · data {seen_all.time.min():%Y-%m-%d %H:%M} to "
           f"{seen_all.time.max():%Y-%m-%d %H:%M} UTC · times are UTC")
k = st.columns(5)
k[0].metric("Characters seen", f"{seen.groupby('region').name.nunique().sum():,}")
k[1].metric("Characters profiled", f"{len(latest):,}")
k[2].metric("Rosters", f"{latest.dropna(subset='roster').groupby('region').roster.nunique().sum():,}")
k[3].metric("Lobbies", f"{seen.groupby('region').lobby.nunique().sum():,}")
k[4].metric("Median item level", f"{latest.ilvl.median():.1f}" if len(latest) else "-")

tab_a, tab_p, tab_g, tab_s, tab_b = st.tabs(["Activity", "Population", "Gear", "Gems & stone", "Build"])

with tab_a:
    daily = seen.assign(day=(seen.time - RESET).dt.date).groupby(["day", "region"]).name.nunique().reset_index(name="characters")
    byraid = seen.groupby(["raid", "region"]).lobby.nunique().reset_index(name="lobbies")
    two(
        (px.bar(daily, x="day", y="characters", color="region", barmode="group", color_discrete_map=REGION,
                title="Characters seen per game day (10:00 UTC reset to reset)"), daily),
        (px.bar(byraid.sort_values("lobbies"), y="raid", x="lobbies", color="region", barmode="group",
                orientation="h", color_discrete_map=REGION, title="Lobbies per raid"), byraid),
    )
    # one point per round: a machine's uninterrupted stretch in one region
    s = seen.sort_values(["machine", "ms"])
    new = (s.machine != s.machine.shift()) | (s.region != s.region.shift()) | (s.time.diff() > ROUND_GAP)
    s["round"] = new.cumsum()
    rounds = s.groupby("round").agg(
        region=("region", "first"), machine=("machine", "first"), start=("time", "first"), end=("time", "last"),
        characters=("name", "nunique"), lobbies=("lobby", "nunique")).sort_values("start").reset_index(drop=True)
    rounds["minutes"] = ((rounds.end - rounds.start).dt.total_seconds() / 60).round(1)
    chart(px.line(rounds, x="start", y="characters", color="region", color_discrete_map=REGION, markers=True,
                  hover_data=["end", "minutes", "lobbies", "machine"],
                  title="Characters seen per round (one point per region turn, at its start)"), rounds)

    # running totals per region, read at each round's end
    first = s.groupby(["region", "name"]).time.min()
    # the end of the second round a character was seen in
    ends = s.groupby("round").time.max()
    rr = s[["region", "name", "round"]].drop_duplicates()
    e = rr.assign(end=rr["round"].map(ends)).sort_values("end")
    again = e[e.groupby(["region", "name"]).cumcount() == 1].set_index(["region", "name"]).end
    with_roster = prof.dropna(subset="roster")
    # a character counts once another character of its roster is profiled too: the first one of a roster when the
    # second comes, every later one at once
    known = with_roster.groupby(["region", "roster", "name"]).time.min().reset_index().sort_values("time")
    g = known.groupby(["region", "roster"]).time
    known["alt"] = known.time.where(g.cumcount() > 0, g.shift(-1))
    with_alt = known.dropna(subset="alt").set_index(["region", "name"])["alt"]
    roster_first = with_roster.groupby(["region", "roster"]).time.min()

    def upto(events, region, t):
        e = events[events.index.get_level_values(0) == region].sort_values().values
        return e.searchsorted(t.to_datetime64(), side="right")

    rows = []
    for r in rounds.itertuples():
        t = r.end
        rows += [{"region": r.region, "end": t, "metric": m, "characters": int(upto(ev, r.region, t))}
                 for m, ev in [("unique characters", first), ("another of its roster seen", with_alt),
                               ("seen in 2+ rounds", again)]]
        rows.append({"region": r.region, "end": t, "metric": "rosters",
                     "characters": int(upto(roster_first, r.region, t))})
    cum = pd.DataFrame(rows)
    chars = cum[cum.metric != "rosters"]
    chart(px.line(chars, x="end", y="characters", color="metric", facet_col="region", markers=True,
                  color_discrete_sequence=SERIES,
                  title="Characters so far (running totals, at each round's end)")
          .for_each_annotation(lambda a: a.update(text=a.text.split("=")[-1])).update_layout(legend=dict(orientation="h", yanchor="bottom", y=1.05, x=0, title="")),
          chars.pivot_table(index=["region", "end"], columns="metric", values="characters").reset_index(), top=90)
    ros = cum[cum.metric == "rosters"].rename(columns={"characters": "rosters"})
    chart(px.line(ros, x="end", y="rosters", color="region", color_discrete_map=REGION, markers=True,
                  title="Unique rosters so far (running total, at each round's end)").update_layout(legend=dict(orientation="h", yanchor="bottom", y=1.05, x=0, title="")),
          ros.drop(columns="metric"), top=80)
    # coverage: seen names with any profile answer (offline ones included)
    asked = prof.groupby("region").name.apply(set)
    cov = pd.DataFrame([{"region": r, "seen": len(n := set(g.name)), "profiled": len(n & asked.get(r, set())),
                         "share": len(n & asked.get(r, set())) / max(len(n), 1)} for r, g in seen.groupby("region")])
    st.subheader("Coverage")
    st.dataframe(cov.style.format({"share": "{:.1%}"}), hide_index=True)

    # lobby titles, normalised (lower case, trimmed, spaces collapsed); each lobby counts once per title it had
    st.subheader("Lobby titles")
    titled = with_diff(seen.dropna(subset="title1")[["region", "lobby", "raid", "content", "difficulty", "title1", "title2"]]
                       .drop_duplicates())
    c1, c2 = st.columns(2)
    raid_f = c1.selectbox("Raid", ["All"] + [r for r in RAIDS.values() if r in set(titled.raid)])
    if raid_f != "All":
        titled = titled[titled.raid == raid_f]
    diff_f = c2.selectbox("Difficulty", ["All"] + list(titled.sort_values("difficulty")["diff"].unique()))
    if diff_f != "All":
        titled = titled[titled["diff"] == diff_f]
    st.caption(f"{titled[['region', 'lobby']].drop_duplicates().shape[0]:,} lobbies with titles recorded "
               "(titles are recorded since 2026-12-10).")
    for col, t, label in zip(st.columns(2), ["title1", "title2"], ["Title", "Second string"]):
        n = titled[t].str.lower().str.strip().str.replace(r"\s+", " ", regex=True)
        f = (titled.assign(t=n)[n != ""].drop_duplicates(["region", "lobby", "t"]).t.value_counts()
             .rename_axis(label.lower()).reset_index(name="lobbies"))
        f["share"] = f.lobbies / max(f.lobbies.sum(), 1)
        with col:
            st.markdown(f"**{label}**")
            st.dataframe(f.style.format({"share": "{:.1%}"}), hide_index=True, height=500)

def band(ilvl):
    return 0 if ilvl < 1640 else min(int(ilvl // 10 * 10), 1770)


def band_name(b):
    return "<1640" if b == 0 else "1770+" if b == 1770 else f"{b}-{b + 9}"


def vs(df, x, title, pct=True, height=None):
    fig = px.bar(df.dropna(subset="share") if pct else df, y=x, x="share" if pct else "value", color="source", barmode="group", orientation="h",
                 color_discrete_map=SOURCE, title=title, height=height)
    if pct:
        fig.update_xaxes(tickformat=".0%")
    fig.update_layout(legend=dict(orientation="h", yanchor="bottom", y=1.0, x=0, title=""))
    chart(fig.update_yaxes(categoryorder="array", categoryarray=list(dict.fromkeys(df[x]))[::-1], title=""),
          df.pivot_table(index=x, columns="source", values=["value", "share"], sort=False).reset_index(), top=80)


with tab_p:
    try:
        b = bible()
    except Exception as e:
        b = None
        st.warning(f"lostark.bible not fetched ({e}); showing ours only")
    st.caption("Ours: characters in public Find Party lobbies (mostly 1700+), each at its latest profile, with the "
               "sidebar filters. lostark.bible: every character it has looked up"
               + (f", updated {b['lastUpdate'][:16].replace('T', ' ')} UTC." if b else "."))
    rosters = latest.dropna(subset="roster").groupby(["region", "roster"]).ilvl.max().reset_index()
    sup = latest["class"].isin(SUPPORTS)
    top = latest.class_name.value_counts()
    k = st.columns(5)
    k[0].metric("Characters", f"{len(latest):,}", f"lostark.bible {b['numCharacters']:,}" if b else None, "off", delta_arrow="off")
    k[1].metric("Rosters", f"{len(rosters):,}", f"lostark.bible {b['numRosters']:,}" if b else None, "off", delta_arrow="off")
    k[2].metric("Average roster size", f"{len(latest.dropna(subset='roster')) / max(len(rosters), 1):.2f}",
                f"lostark.bible {b['numCharacters'] / b['numRosters']:.2f}" if b else None, "off", delta_arrow="off",
                help="Ours counts only the characters seen in lobbies, so it is far below a roster's real size.")
    k[3].metric("Support classes", f"{sup.mean():.1%}",
                f"lostark.bible {b['globalSupportPct']:.1%} by engraving" if b else None, "off", delta_arrow="off",
                help="Ours: Bard, Paladin, Artist and Valkyrie of any spec. lostark.bible counts support engravings.")
    k[4].metric("Most popular class", top.index[0] if len(top) else "-",
                f"lostark.bible {CLASSES[next(c for c, n in BIBLE_CLASS.items() if n == max(b['classCounts']['0'], key=b['classCounts']['0'].get))]}"
                if b else None, "off", delta_arrow="off")

    # characters per class, at lostark.bible's item level thresholds
    floors = ["0", "1600", "1640", "1660", "1680", "1700", "1720", "1740", "1760", "1780", "1800"]
    floor = st.selectbox("Characters per class: item level", floors, index=floors.index("1700"),
                         format_func=lambda f: "All item levels" if f == "0" else f + "+")
    ours = latest[latest.ilvl >= int(floor)].groupby("class").size()
    rows = [{"class": CLASSES[c], "source": "ours", "value": int(ours.get(c, 0))} for c in CLASSES]
    if b:
        rows += [{"class": CLASSES[c], "source": "lostark.bible", "value": b["classCounts"][floor].get(k_, 0)}
                 for c, k_ in BIBLE_CLASS.items()]
    cls = pd.DataFrame(rows)
    cls["share"] = cls.value / cls.groupby("source").value.transform("sum")
    cls = cls.sort_values(["source", "share"], ascending=[False, False])
    vs(cls, "class", f"Characters per class ({'all' if floor == '0' else floor + '+'}), share of each source",
       height=850)

    # item level bands; shares within 1700+, where the lobbies see everyone
    def bands(ilvls, bible_key):
        o = ilvls.map(band).value_counts()
        r = [{"band": k_, "source": "ours", "value": int(o.get(k_, 0))} for k_ in range(1770, 1630, -10)] + \
            [{"band": 0, "source": "ours", "value": int(o.get(0, 0))}]
        if b:
            r += [{"band": k_, "source": "lostark.bible", "value": n} for k_, n in b[bible_key]]
        df = pd.DataFrame(r)
        hi = df.band >= 1700
        df["share"] = df.value.where(hi) / df[hi].groupby("source").value.transform("sum").reindex(df.index)
        df["band"] = df.band.map(band_name)
        return df

    c1, c2 = st.columns(2)
    with c1:
        vs(bands(latest.ilvl, "ilvlCounts"), "band", "Characters by item level (share of 1700+)")
    with c2:
        vs(bands(rosters.ilvl, "rosterIlvlCounts"), "band", "Rosters by highest item level seen (share of 1700+)")

    # support share by raid band
    rows = []
    for key, raid in BIBLE_BANDS.items():
        lo, hi = map(int, key.split("-"))
        inb = latest[(latest.ilvl >= lo) & (latest.ilvl < hi)]
        lab = f"{raid} ({lo}+)" if hi == 9999 else f"{raid} ({lo}-{hi})"
        rows.append({"raid": lab, "source": "ours", "value": len(inb), "share": inb["class"].isin(SUPPORTS).mean()
                     if len(inb) >= 30 else None})
        if b:
            rows.append({"raid": lab, "source": "lostark.bible (by engraving)", "value": None,
                         "share": b["supportBalance"].get(key)})
            if hi == 9999 and str(lo) in b["classCounts"]:
                cc = b["classCounts"][str(lo)]
                rows.append({"raid": lab, "source": "lostark.bible", "value": sum(cc.values()),
                             "share": sum(cc.get(BIBLE_CLASS[c], 0) for c in SUPPORTS) / sum(cc.values())})
    vs(pd.DataFrame(rows), "raid", "Support share by raid band (ours and lostark.bible by class; lostark.bible "
       "also by engraving; ours needs 30+ characters)")

    reg = latest.groupby("region").size()
    rows = [{"region": f"{r} / {BIBLE_REGION.get(r, r)}", "source": "ours", "value": int(n)} for r, n in reg.items()]
    if b:
        rows += [{"region": f"{o} / {t}", "source": "lostark.bible", "value": b["charsByRegion"].get(t, 0)}
                 for o, t in BIBLE_REGION.items()]
    reg = pd.DataFrame(rows)
    reg["share"] = reg.value / reg.groupby("source").value.transform("sum")
    vs(reg, "region", "Characters per region (ours depends on hours watched per region)", height=300)
    st.caption("Not compared: class engravings (not worked out from the Ark Passive) and characters per world (lobbies "
               "do not show the world).")

    st.subheader("More")
    two(
        (px.histogram(latest, x="ilvl", color="region", barmode="overlay", nbins=60, color_discrete_map=REGION,
                      title="Item level"), None),
        (px.histogram(latest, x="cp", color="region", barmode="overlay", nbins=60, color_discrete_map=REGION,
                      title="Combat power"), None),
    )
    med = latest.groupby("class_name").agg(characters=("name", "size"), median_ilvl=("ilvl", "median"),
                                           median_cp=("cp", "median")).reset_index().sort_values("median_cp")
    chart(px.bar(med, y="class_name", x="median_cp", orientation="h", height=750,
                 title="Median combat power by class", color_discrete_sequence=SERIES[:1]), med)
    sample = latest.sample(min(len(latest), 5000), random_state=0)
    per_roster = latest.dropna(subset="roster").groupby(["region", "roster"]).size().reset_index(name="characters")
    two(
        px.scatter(sample, x="ilvl", y="cp", color="region", opacity=0.4, color_discrete_map=REGION,
                   hover_data=["name", "class_name"], title="Item level vs combat power (≤5000 sampled)"),
        px.histogram(per_roster, x="characters", color="region", barmode="group", color_discrete_map=REGION,
                     title="Characters seen per roster"),
    )
    # each raid's difficulties side by side; lobbies seen before difficulty was recorded are "unknown"
    raid_ilvl = (seen[["region", "name", "raid", "content", "difficulty"]].drop_duplicates()
                 .merge(latest[["region", "name", "ilvl", "cp"]]))
    order = {r: i for i, r in enumerate(list(RAIDS.values()) + ["other"])}
    raid_ilvl = raid_ilvl.assign(o=raid_ilvl.raid.map(order), dl=raid_ilvl.difficulty.fillna(99)).sort_values(["o", "dl"])
    raid_ilvl["lobby"] = raid_ilvl.raid + "<br>" + with_diff(raid_ilvl)["diff"]
    for y, what in [("ilvl", "Item level"), ("cp", "Combat power")]:
        chart(px.box(raid_ilvl, x="lobby", y=y, color="region", color_discrete_map=REGION, points=False,
                     title=f"{what} by raid lobby and difficulty", height=500)
              .update_xaxes(title="", categoryorder="array", categoryarray=list(dict.fromkeys(raid_ilvl.lobby))))

with tab_g:
    hon = piece.pivot_table(index="slot_name", columns="honing", values="name", aggfunc="size", fill_value=0)
    hon = hon.reindex([s for s in SLOTS.values() if s in hon.index])
    q = piece[piece.slot < 6].assign(kind=lambda x: x.slot.map(lambda s: "Weapon" if s == 0 else "Armour"))
    adv = q.groupby("kind").adv.value_counts(normalize=True).mul(100).rename("percent").reset_index()
    two(
        (px.imshow(hon, aspect="auto", color_continuous_scale="Blues", labels=dict(x="honing", y="", color="pieces"),
                   title="Honing level by slot (pieces)"), hon.reset_index()),
        (px.bar(adv.assign(adv=adv.adv.astype(str)), x="adv", y="percent", color="kind", barmode="group",
                color_discrete_sequence=SERIES, category_orders={"adv": [str(i) for i in sorted(adv.adv.unique())]},
                title="Advanced honing (% of pieces)").update_xaxes(type="category"), adv),
    )
    arm = piece[piece.slot.between(1, 5)].groupby(KEY).honing.mean().rename("armour_honing")
    wpn = piece[piece.slot == 0].set_index(KEY)[["honing", "ilvl"]].rename(columns={"honing": "weapon_honing"})
    hw = wpn.join(arm).reset_index()
    hw = hw.sample(min(len(hw), 5000), random_state=0)
    two(
        px.histogram(q, x="quality", color="kind", barmode="overlay", histnorm="percent", nbins=101,
                     color_discrete_sequence=SERIES, title="Quality (% of pieces)"),
        px.scatter(hw, x="armour_honing", y="weapon_honing", color="ilvl", opacity=0.5, color_continuous_scale="Blues",
                   title="Weapon vs mean armour honing (≤5000 sampled)"),
    )
    # spending: compare with HF analytics' Spending tab (honing rate)
    fig, table = honing_fig(prof, d["piece"])
    chart(fig.update_layout(height=460), table)

with tab_s:
    gem["kind"] = gem.damage.map({1: "Damage", 0: "Cooldown"})
    lv = gem.groupby(["level", "kind"]).size().reset_index(name="gems")
    bound = gem.groupby("level").bound.mean().reset_index(name="bound share")
    two(
        (px.bar(lv, x="level", y="gems", color="kind", barmode="group", color_discrete_sequence=SERIES,
                title="Gem levels"), lv),
        (px.bar(bound, x="level", y="bound share", color_discrete_sequence=SERIES[:1], title="Bound share by level"), bound),
    )
    pc = gem.groupby(KEY).agg(gems=("level", "size"), mean_level=("level", "mean"), ilvl=("ilvl", "first")).reset_index()
    two(
        px.histogram(pc, x="mean_level", nbins=40, color_discrete_sequence=SERIES[:1], title="Mean gem level per character"),
        px.histogram(pc, x="gems", color_discrete_sequence=SERIES[:1], title="Gems equipped per character"),
    )
    ability = names()["ability"]
    for e in ["e1", "e2"]:
        stone[e] = stone[e].map(ability).fillna(stone[e].astype(str))
    nodes = stone.groupby(["n1", "n2"]).size().reset_index(name="stones")
    nodes["nodes"] = nodes.n1.astype(str) + "/" + nodes.n2.astype(str)
    pairs = stone.assign(pair=stone[["e1", "e2"]].min(axis=1).astype(str) + " + " + stone[["e1", "e2"]].max(axis=1).astype(str))
    top = pairs.groupby("pair").size().reset_index(name="stones").nlargest(20, "stones").sort_values("stones")
    two(
        (px.bar(nodes.nlargest(15, "stones").sort_values("stones"), y="nodes", x="stones", orientation="h",
                color_discrete_sequence=SERIES[:1], title="Ability stone nodes (top 15)"), nodes),
        px.histogram(stone, x="n3", color_discrete_sequence=SERIES[1:2], title="Ability stone negative nodes"),
    )
    chart(px.bar(top, y="pair", x="stones", orientation="h", color_discrete_sequence=SERIES[:1], height=600,
                 title="Ability stone engraving pairs (top 20)"))

with tab_b:
    build_tab(latest, DB.stat().st_mtime)
