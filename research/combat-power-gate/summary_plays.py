"""python summary_plays.py every|noise|saved <file>: what `play_check` wrote: the exact walks; noise of a play with luck and without;
what planning again saves. against <file> <other>: how much dearer the other file's plays are, case by case"""
import sys
mode = sys.argv.pop(1)
def every():
    import json,sys,collections
    R=[json.loads(l) for l in open(sys.argv[1])]
    print(len(R),"exact cases, longest walks",sorted(r["ways"] for r in R)[-3:],"accounts",len({r["cp"] for r in R}))
    by=collections.defaultdict(list)
    for r in R: by[r["turns"],r["way"]].append(r)
    for k,v in sorted(by.items()):
        rel=lambda r,f:abs(r[f])/max(1,r["gold"])
        luck=[r for r in v if r["ways"]>1]
        print(k,len(v),"with luck",len(luck),"max limit",max(r["limit"] for r in v),"worst rel off: good %.1e bad %.1e"%(max(rel(r,"off") for r in v),max(rel(r,"off, bad guesses") for r in v)),"chance %.0e"%max(r["chance off"] for r in v),"| wrong chances: caught %d, median off %.2f%%"%(sum(rel(r,"off, wrong chances")>1e-7 for r in luck),100*sorted(rel(r,"off, wrong chances") for r in luck)[len(luck)//2] if luck else 0))
def noise():
    import json,sys,numpy as np
    R=[json.loads(l) for l in open(sys.argv[1])]
    W=["kept","upgrades","streaks","taps","groups"]
    for need in (1,4,8):
      for w in W:
        rs=[(r,x) for r in R for x in r["rows"] if x["need"]==need and x["way"]==w]
        if not rs: continue
        ratio=[];srel=[];z=[];sec=[];n=[];raw=[];pp=[];tot=[0,0,0]
        for r,x in rs:
            a=np.array(x["plays"]);g,s=a[:,0],a[:,1]
            if not np.isfinite(a).all(): continue
            if g.mean()<=0: continue
            sec.append(x["seconds"]/len(a));n.append(len(a))
            raw.append(g.std(ddof=1)/g.mean());srel.append(s.std(ddof=1)/s.mean())
            if g.std()>0 and s.std()>0: ratio.append((g.std(ddof=1)/s.std(ddof=1)))
            d=g-s; 
            if d.std()>0: z.append(d.mean()/(d.std(ddof=1)/len(a)**.5))
            tot[0]+=s.mean();tot[1]+=x["planned"];tot[2]+=s.var(ddof=1)/len(a)
        q=lambda v,p:np.quantile(v,p)
        print(need,f"{w:9}","n",len(raw),"plays med",int(np.median(n)),"ms/play %.1f"%(1e3*np.median(sec)),"| sd/mean raw %.1f%% score %.2f%% (p90 %.1f%%)"%(100*np.median(raw),100*np.median(srel),100*q(srel,.9)),"| times less: med %.1f p10 %.1f"%(np.median(ratio),q(ratio,.1)),"| z luck mean %.2f sd %.2f"%(np.mean(z),np.std(z)),"| pooled plan/score %+.2f%% ±%.2f"%(100*(tot[1]/tot[0]-1),100*tot[2]**.5/tot[0]))
    print("pairs: sd of a difference to 'kept' over raw sd of kept: raw, score")
    for need in(1,4,8):
      for w in W[1:]:
        A=[];B=[];C=[]
        for r in R:
            x={y["way"]:np.array(y["plays"]) for y in r["rows"] if y["need"]==need}
            if w not in x: continue
            m=min(len(x["kept"]),len(x[w])); 
            if m<8 or not np.isfinite(x["kept"]).all() or x["kept"][:m,0].std()==0: continue
            k,v=x["kept"][:m],x[w][:m]; sd=k[:,0].std()
            A.append((k[:,0]-v[:,0]).std()/sd);B.append((k[:,1]-v[:,1]).std()/sd); 
            if v[:,0].std()>0:C.append(np.corrcoef(k[:,0],v[:,0])[0,1])
        if not A: continue
        print(need,w,"raw %.2f score %.3f corr raw %.2f"%(np.median(A),np.median(B),np.median(C)))
def saved():
    import json,sys,numpy as np
    R=[json.loads(l) for l in open(sys.argv[1])]
    for need in(1,4,8):
      for w in("upgrades","streaks","taps","groups"):
        out=[]
        for f in (1,0,2):
            d=v=t=0
            for r in R:
                x={y["way"]:np.array(y["plays"]) for y in r["rows"] if y["need"]==need}
                if w not in x: continue
                m=min(len(x["kept"]),len(x[w])); k,p=x["kept"][:m],x[w][:m]
                if not (np.isfinite(k).all() and np.isfinite(p).all()): continue
                e=p[:,2] if f==2 else k[:,f]-p[:,f]
                d+=e.mean(); v+=e.var(ddof=1)/m; t+=k[:,1].mean()
            out.append("%+.2f%% ±%.2f"%(100*d/t,100*v**.5/t) if t else "none")
        print("+%d"%need,w,"| by score",out[0],"| raw, same luck",out[1],"| `saved`",out[2])
    for part in (0,.3,1,3):
        for need in(1,4,8):
            a=[(x["planned"],np.array(x["plays"])[:,1]) for r in R if r["owned"]==part for x in r["rows"] if (x["need"],x["way"])==(need,"kept")]
            s=sum(x.mean() for _,x in a); print("owned",part,"+%d plan over kept policy's cost %+.2f%% ±%.2f"%(need,100*(sum(p for p,_ in a)/s-1),100*sum(x.var(ddof=1)/len(x) for _,x in a)**.5/s),end="; ")
        print()
def against():
    import json,numpy as np
    A,B=[{(r["cp"],r["owned"],x["need"]):np.array(x["plays"])[:,1] for l in open(f) for r in [json.loads(l)] for x in r["rows"] if x["way"]=="kept"} for f in sys.argv[1:3]]
    for part in (None,0,.3,1,3):
      for need in (1,4,8):
        by={}; low=0; one=[]
        for k in A.keys()&B.keys():
            if k[2]!=need or part not in (None,k[1]): continue
            a,b=A[k],B[k]; m=min(len(a),len(b)); d=b[:m]-a[:m]
            # an account's cases may share gem runs: their errors add up as if they all did
            x=by.setdefault(k[0],[0,0]); x[0]+=d.mean(); x[1]+=d.std(ddof=1)/m**.5
            low+=a.mean(); one.append((100*d.mean()/max(1,a.mean()),k))
        one.sort(); v=[x[0] for x in one]
        print("owned",part,"+%d"%need,"n",len(one),"dearer by %+.2f%% ±%.2f"%(100*sum(x[0] for x in by.values())/low,100*sum(x[1]**2 for x in by.values())**.5/low),"| cases: median %+.2f, tenths %+.1f to %+.1f, worst"%(np.median(v),np.quantile(v,.1),np.quantile(v,.9)),["%+.0f%% %d"%(x[0],x[1][0]) for x in one[-3:]])
{"every": every, "noise": noise, "saved": saved, "against": against}[mode]()
