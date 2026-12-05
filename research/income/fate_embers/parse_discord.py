# Parses the friend's Discord ember archive (DiscordChatExporter HTML) into one row per drop.
# Usage: python -P parse_discord.py <folder> [<folder with the thread export> ...]
import sys, os, re, glob, csv
from datetime import datetime
from bs4 import BeautifulSoup

OUT = os.path.join(os.path.dirname(os.path.abspath(__file__)), 'discord_drops.csv')
MARKER = re.compile(r'^(20\d\d [\^v]|merry christmas|happy new year|update as of)|x\.com/')

# (regex on a cleaned label, category, item, size)
RULES = [
    (r'^(\d+(?:\.\d+)?)\s*k\s*g\s*o+ld|^(\d+(?:\.\d+)?)k(?: gold)?(?: bar)?$', 'gold', 'gold', None),
    (r'^(\d+(?:\.\d+)?)\s*(k|mil) sil', 'silver', 'silver', None),
    (r'^honing (?:mats )?\(?(s|m|l)\)?$|^honing a(s)$', 'honing_chest', 'honing chest', None),
    (r'^honing support$', 'honing_single', 'support chest', None),
    (r'^honing leap|^25 leaps$', 'honing_single', 'leapstones', None),
    (r'^honing shard', 'honing_single', 'shards', None),
    (r'^guardian stone', 'honing_single', 'guardian stones', None),
    (r'^weapon stone|^red stones$', 'honing_single', 'destruction stones', None),
    (r'^legendary card pack$', 'card', 'legendary card pack', None),
    (r'^happiness card pack$', 'card', 'happiness card pack', None),
    (r'^legendary selector$', 'card', 'legendary card selector', None),
    (r'^legendary card|^legendary$', 'card', 'legendary card', None),
    (r'^epic (card|car)s?$|^purple card$', 'card', 'epic card', None),
    (r'^epic selection$', 'card', 'epic card selector', None),
    (r'^(xp card|card xp|xp carfd|sorc xp)$', 'xp_card', 'card xp', None),
    (r'relic engraving selector', 'engraving', 'relic engraving selector', None),
    (r'relic', 'engraving', 'relic engraving', None),
    (r'^astrogem (?:order |chest )?\(?(s|m|l)\b', 'astrogem', 'astrogem chest', None),
    (r'^epic astrogem', 'astrogem', 'epic astrogem', None),
    # Jan-Feb 2025 only
    (r'^weapon trans', 'other', 'weapon transcendence', None),
    (r'^armor trans', 'other', 'armor transcendence', None),
    (r'^weapon tap', 'other', 'weapon taps', None),
    (r'^armor tap', 'other', 'armor taps', None),
    (r'destiny shard', 'other', 'destiny shards 2k', None),
    (r'destiny stone', 'other', 'destiny stone', None),
    (r'^(weap )?honing book|hellfire book|honing scroll|^adv honing', 'other', 'advanced honing book', None),
]


def clean(t):
    t = t.lower().strip()
    t = re.sub(r'https?://\S+', '', t)
    t = re.sub(r'\b(left|right|top|btm)\b|\((left|right)\)', '', t)
    t = re.sub(r'^[;\s]+|\s+$', '', t)
    t = re.sub(r'^(pally|wynknight|gawrfield)\s*-?\s*', '', t)
    t = t.replace('honign', 'honing').replace('siler', 'silver').replace('w1mil', '1mil').replace('1 mil', '1mil').replace('10kg old', '10k gold')
    t = t.replace('stonesa', 'stones').replace('silver silver', 'silver')
    return re.sub(r'\s+', ' ', t).strip()


def classify(label):
    for rx, cat, item, size in RULES:
        m = re.search(rx, label)
        if m:
            g = next((x for x in m.groups() if x), None) if m.groups() else None
            if cat == 'gold':
                return cat, item, str(int(float(g) * 1000))
            if cat == 'silver':
                n = float(g) * (1000 if m.group(2) == 'k' else 1_000_000)
                return cat, item, str(int(n))
            if cat in ('honing_chest', 'astrogem') and g:
                return cat, item, g.upper()
            return cat, item, size or ''
    return 'other', label, ''


def split_label(t):
    # one message can show several embers: lines, "+", "2x"
    parts = [p for p in re.split(r'\n|\+', t) if p.strip()]
    out = []
    for p in parts:
        p = clean(p)
        m = re.match(r'^(.*?)\s*2x$|^2x\s*(.*)$', p)
        if m:
            out += [m.group(1) or m.group(2)] * 2
        else:
            out.append(p)
    return out


def messages(path):
    soup = BeautifulSoup(open(path, encoding='utf-8').read(), 'html.parser')
    for m in soup.select('.chatlog__message-container'):
        ts = m.select_one('.chatlog__timestamp, .chatlog__short-timestamp, .chatlog__system-notification-timestamp')
        t = datetime.strptime(ts['title'], '%A, %B %d, %Y %I:%M %p')
        c = m.select_one('.chatlog__content')
        txt = c.get_text('\n', strip=True) if c else ''
        txt = re.sub(r'\s*\(edited\)$', '', txt)
        system = m.select_one('.chatlog__system-notification-content') is not None
        imgs = len(m.select('.chatlog__attachment, .chatlog__embed')) + len(re.findall(r'cdn\.discordapp\.com/attachments', txt))
        yield dict(time=t, id=m['data-message-id'], text=txt, imgs=imgs, system=system)


def drops(path, channel):
    msgs = list(messages(path))
    rows, i = [], 0
    while i < len(msgs):
        m = msgs[i]
        i += 1
        if m['system'] or MARKER.search(m['text'].lower()) or not (m['text'] or m['imgs']):
            continue
        text, note = m['text'], ''
        # label posted alone, image in the next message
        if m['imgs'] == 0 and i < len(msgs) and msgs[i]['imgs'] and not msgs[i]['text'] \
                and (msgs[i]['time'] - m['time']).total_seconds() < 600:
            i += 1
        elif m['imgs'] == 0:
            note = 'no image'
        # 2026: one channel or thread per drop type, messages are running numbers ("28 29" = two drops)
        n = 2 if re.match(r'^\d+\s+(and\s+)?\d+\b', text) else 1
        sel = ' selector' if re.search(r'selec', text.lower()) else ''
        if '/' in channel:
            cat, item, size = classify(clean(channel.split('/')[1]))
            for _ in range(n):
                rows.append(dict(time_utc=m['time'].strftime('%Y-%m-%d %H:%M'), channel=channel, message_id=m['id'],
                                 raw=text.replace('\n', ' / '), category=cat, item=item + sel, size=size, note=note))
            continue
        if channel == 'engravings':
            labels = ['relic engraving' + sel] * n
        elif channel == 'xp-card':
            labels = ['xp card']
        elif not text:
            labels = ['']
        else:
            labels = split_label(text)
        for lab in labels:
            cat, item, size = classify(clean(lab)) if lab else ('unlabeled', '', '')
            rows.append(dict(time_utc=m['time'].strftime('%Y-%m-%d %H:%M'), channel=channel, message_id=m['id'],
                             raw=text.replace('\n', ' / '), category=cat, item=item, size=size, note=note))
    return rows


def main():
    rows, seen = [], set()
    # later folders win; a channel id read once is skipped
    for d in reversed(sys.argv[1:]):
        for f in sorted(glob.glob(os.path.join(d, 'arl_*.html'))):
            parent, name, cid = re.search(r'#archive - (.+?) - (.+?) \[(\d+)\]', f).groups()
            if cid in seen:
                continue
            seen.add(cid)
            rows += drops(f, name if parent == 'fate embers!' else f'{parent}/{name}')
    rows.sort(key=lambda r: (r['time_utc'], r['message_id']))
    with open(OUT, 'w', newline='', encoding='utf-8') as fh:
        w = csv.DictWriter(fh, fieldnames=list(rows[0]))
        w.writeheader()
        w.writerows(rows)
    print(len(rows), 'drops ->', OUT)


if __name__ == '__main__':
    main()
