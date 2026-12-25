"""python summary_honing_small.py <honing_small.jsonl>: three honing upgrades with owned materials, over the exact best play"""
import json,sys
R=[json.loads(l) for l in open(sys.argv[1])]
print("need size n exact_k | best by streaks, best by success only, planned by streaks, by taps, by upgrades, never again, stock ignored : pooled %, p90, worst")
for need in [0.4,0.8,1.2]:
  for size in sorted({r['size'] for r in R}):
    q=[r for r in R if (r['need'],r['size'])==(need,size) and r['exact'] and r['plan']]
    e=sum(r['exact'] for r in q)
    if not e: continue
    f=lambda k:(100*(sum(r[k] for r in q)/e-1),*(sorted(100*(r[k]/max(r['exact'],1)-1) for r in q)[i] for i in (int(.9*len(q)),-1)))
    print(need,size,len(q),round(e/len(q)/1e3),*("| %.2f %.1f %.1f"%f(k) for k in ("best out","best success","streak","tap","again","plan","ignored")))
