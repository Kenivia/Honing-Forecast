"""python summary_piles.py <piles.jsonl>: owned gems in the whole plan: saved in % by the plan, by the rule and by
cutting each gem against what is really still to pay, and on how many accounts the last is clearly worse / better"""
import json,sys
m=lambda v:sum(v)/len(v)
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
