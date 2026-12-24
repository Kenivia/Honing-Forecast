# PreToolUse guard for Bash and PowerShell: git that changes history or branches is refused in the main repo and
# allowed in the local repos inside it (OWN). Unclear targets are refused. Commands made only of `cd` and git on
# those are approved without a prompt.
import json
import os
import re
import shlex
import subprocess
import sys

ROOT = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
OWN = [
    os.path.join(ROOT, "crates", "market"),
    os.path.join(ROOT, "scanner_setup", "game_files", "history"),
]
MUTATING = {"commit", "merge", "push", "pull", "rebase", "reset", "cherry-pick", "switch", "clean", "tag", "branch", "am"}
CD = {"cd", "chdir", "pushd", "set-location", "sl"}
INDIRECT = re.compile(r"\$\(|`|<\(|\b(bash|sh|zsh|pwsh|powershell|cmd)(\.exe)?\b|invoke-expression|\biex\b|\beval\b", re.I)
MENTION = re.compile(r"\bgit(\.exe)?\b.*\b(" + "|".join(map(re.escape, MUTATING)) + r")\b", re.I | re.S)


def norm(p):
    return os.path.normcase(os.path.realpath(p))


def split(cmd):
    """Top-level segments, split on unquoted ; & | and newlines."""
    out, cur, q, i = [], "", None, 0
    while i < len(cmd):
        c = cmd[i]
        if q:
            q = None if c == q else q
            cur += c
        elif c in "'\"":
            q = c
            cur += c
        elif c in ";&|\n":
            out.append(cur)
            cur = ""
        else:
            cur += c
        i += 1
    out.append(cur)
    return [s.strip() for s in out if s.strip()]


def words(seg):
    lx = shlex.shlex(seg, posix=True)
    lx.whitespace_split = True
    lx.escape = ""
    return list(lx)


def path(base, p):
    if base is None or "$" in p or "%" in p:
        return None
    p = os.path.expanduser(p)
    m = re.match(r"^/([a-zA-Z])(/|$)", p)
    if m:
        p = m.group(1) + ":/" + p[3:]
    return os.path.normpath(os.path.join(base, p))


def toplevel(d):
    if d is None or not os.path.isdir(d):
        return None
    r = subprocess.run(["git", "-C", d, "rev-parse", "--show-toplevel"], capture_output=True, text=True)
    if r.returncode == 0:
        return norm(r.stdout.strip())
    # a bare repo has no work tree
    r = subprocess.run(["git", "-C", d, "rev-parse", "--is-bare-repository", "--absolute-git-dir"], capture_output=True, text=True)
    bare, _, folder = r.stdout.strip().partition("\n")
    return norm(folder) if bare == "true" else None


def git_call(w, cwd):
    """(subcommand, target dir) of a git invocation, target None when unclear; None when w is not git."""
    i = 0
    while i < len(w) and (w[i] == "&" or re.match(r"^[A-Za-z_]\w*=", w[i])):
        if w[i].upper().startswith(("GIT_DIR=", "GIT_WORK_TREE=")):
            cwd = None
        i += 1
    if i >= len(w) or os.path.basename(w[i]).lower() not in ("git", "git.exe"):
        return None
    i += 1
    d = cwd
    while i < len(w) and w[i].startswith("-"):
        o = w[i]
        if o == "-C" and i + 1 < len(w):
            d = path(d, w[i + 1])
            i += 2
        elif o in ("-c", "--namespace", "--config-env") and i + 1 < len(w):
            i += 2
        elif o.startswith(("--git-dir", "--work-tree")):
            d = None
            i += 1 if "=" in o else 2
        else:
            i += 1
    return (w[i].lower() if i < len(w) else "", d)


def decide(cmd, cwd):
    """('deny', reason), ('allow', reason) or None."""
    cwd = os.path.normpath(cwd) if cwd else None
    own = {norm(p) for p in OWN}
    only_own, seen = True, False
    for seg in split(cmd):
        try:
            w = words(seg)
        except ValueError:
            w = None
        if not w:
            if MENTION.search(seg):
                return ("deny", "git command could not be parsed: run git on its own, without quotes left open")
            only_own = False
            continue
        if w[0].lower() in CD:
            args = [a for a in w[1:] if not a.startswith("-")]
            cwd = path(cwd, args[0]) if args else None
            continue
        call = git_call(w, cwd)
        if call is None:
            if MENTION.search(seg) and INDIRECT.search(seg):
                return ("deny", "git inside another shell or substitution: run git directly so its repo can be checked")
            only_own = False
            continue
        sub, d = call
        seen = True
        top = toplevel(d)
        if top in own:
            continue
        only_own = False
        if sub in MUTATING:
            if top is None:
                return ("deny", f"git {sub}: could not tell which repo it acts on (use plain cd or -C with a literal path)")
            return ("deny", f"git {sub} is not allowed in the main repo; only crates/market and scanner_setup/game_files/history (their own repos) may be changed")
    if only_own and seen:
        return ("allow", "git on the local repos only")
    return None


def main():
    data = json.loads(sys.stdin.buffer.read().decode("utf-8"))
    cmd = (data.get("tool_input") or {}).get("command") or ""
    if not re.search(r"git", cmd, re.I):
        return
    try:
        d = decide(cmd, data.get("cwd"))
    except Exception as e:
        d = ("deny", f"git guard failed ({type(e).__name__}: {e}); run git on its own")
    if d:
        print(json.dumps({"hookSpecificOutput": {
            "hookEventName": "PreToolUse",
            "permissionDecision": d[0],
            "permissionDecisionReason": d[1],
        }}))


main()
