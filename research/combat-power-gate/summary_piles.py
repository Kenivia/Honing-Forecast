"""python summary_piles.py <piles.jsonl>: owned gems in the whole plan: saved in % by the plan, by the rule and by
cutting each gem against what is really still to pay, and on how many accounts the last is clearly worse / better.
python summary_piles.py <after.jsonl> <runs.jsonl>: what buying on after a pile saves an account, and by the runs joined as
`Played::enter` does, by the price of CP at which it stops"""
import json,sys
m=lambda v:sum(v)/len(v)
def after(file,runs):
  R={}
  for l in open(runs):
    if '"run"' in l and (r:=json.loads(l)).get("rule",0)==0 and r["seed"]<256:
      R.setdefault(r["cp"],[]).append([[x[0][i] for i in (0,1,2,4)] for x in r["run"]])
  A=[json.loads(l) for l in open(file)]
  first=lambda r,t: next((k for k,x in enumerate(r) if x[1]>=t),len(r))
  def enter(rs,start):
    t=0
    while True:
      on=[r[k][1] for r in rs if (k:=first(r,t+.02))<len(r)]
      if not on or m(on)>start: return t
      t+=.02
  # up to 8% CP with the pile: runs on file end soon after
  def saves(run,g,start,room):
    s=0
    for price,at,gain,gold in run[first(run,start):]:
      if price>=g or room<=0: break
      s+=g*min(gain,room)-gold; room-=gain
    return s
  at=[enter(R[a["cp"]],a["gain"]) for a in A]
  for g in (3e5,6e5,1e6,1.5e6):
    real=[saves(a["run"],g,0,8-a["gain"]) for a in A]; like=[m([saves(r,g,t,8-a["gain"]) for r in R[a["cp"]]]) for a,t in zip(A,at)]
    by={}
    for a,x in zip(A,real): by.setdefault(a["cp"],[]).append(x)
    err=sum(sum((x-m(v))**2 for x in v)/len(v)/(len(v)-1) for v in by.values())**.5/len(by)
    print(f"{g/1e3:.0f}k a %: saves {m(real)/1e3:.0f}k (±{err/1e3:.0f}), by the runs {m(like)/1e3:.0f}k")
if len(sys.argv)>2: after(*sys.argv[1:]); sys.exit()
P=[json.loads(l) for l in open(sys.argv[1]) if l[0]=='{']
print("need pile western n without | planned rule real (2se) %| real worse/better")
for need in (1,4,8):
  for pile in (12,60):
    for w in (False,True):
      q=[r for r in P if (r['need'],r['pile'],r['western'])==(need,pile,w)]
      if not q: continue
      W=sum(r['without'] for r in q); f=lambda k:100*(1-sum(m([x[0] for x in r[k]]) for r in q)/W)
      d=[[a[0]-b[0] for a,b in zip(r['real'],r['rule'])] for r in q]
      var=lambda v:sum((x-m(v))**2 for x in v)/(len(v)-1)/len(v)
      print(need,pile,w,len(q),f"{W/len(q)/1e3:.0f}k | {100*(1-sum(r['planned'] for r in q)/W):.1f} {f('rule'):.1f} {f('real'):.1f} (±{200*sum(var(v) for v in d)**.5/W:.1f}) | {sum(m(v)>2*var(v)**.5 for v in d)}/{sum(m(v)<-2*var(v)**.5 for v in d)}")
