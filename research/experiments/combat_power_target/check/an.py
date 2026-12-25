import json, sys, collections, numpy as np
R=sys.argv[1]
def g(k): return 0.05e6*100**(k/9)
rise=[x for f in('dps','support') for l in open(f'fr_{f}.jsonl') for x in json.loads(l)['rise']]
print('E1 ladders',len(rise),'worst rise of gold left after a fail',max(r[0] for r in rise))
P=[json.loads(l) for f in('dps','support') for l in open(f'pairs_{f}.jsonl')]
for bare in (True,False):
    q=[p for p in P if p['bare']==bare and p['best'] is not None]
    d=np.array([p['set']-p['best'] for p in q]); s=np.array([p['set'] for p in q]); b=np.array([p['best'] for p in q])
    m=s>1000
    rel=d[m]/s[m]
    print('bare' if bare else 'owned',len(q),'unsolved',sum(p['best'] is None for p in P if p['bare']==bare),'cells over 1k gold',m.sum(),'saving gold mean/max',d.mean().round(1),d.max().round(),'min',d.min().round(2),'rel quantiles 50/90/99/100',np.round(np.quantile(rel,[.5,.9,.99,1])*100,3),'pooled %',(100*d.sum()/s.sum()).round(4))
def pareto(p):
    out=[];top=-1
    for c,x in sorted(p,key=lambda t:(t[0],-t[1])):
        if x>top+1e-9: out.append((c,x)); top=x
    return out
def goods(gs):
    out=[(0.,0.)]
    for r in [i for i,x in enumerate(gs) if x['after'] is None]:
        ch=[(0.,0.)];i=r
        while i is not None:
            ch.append((ch[-1][0]+gs[i]['gold'],ch[-1][1]+gs[i]['pct'])); i=next((j for j,x in enumerate(gs) if x['after']==i),None)
        out=pareto([(a+c,b+d) for a,b in out for c,d in ch])
    return out
def hull(pts):
    o=[]
    for p in pts:
        while len(o)>1 and (o[-1][1]-o[-2][1])*(p[0]-o[-2][0])<=(p[1]-o[-2][1])*(o[-1][0]-o[-2][0]): o.pop()
        o.append(p)
    return o
class St:
    def __init__(s,pts):
        s.c=np.array([p[0] for p in pts]); s.x=np.array([p[1] for p in pts]); h=hull(pts); s.hc=np.array([p[0] for p in h]); s.hx=np.array([p[1] for p in h])
    def T(s,x):
        i=np.searchsorted(s.x,np.asarray(x)-1e-9); return np.where(i<len(s.x),s.c[np.minimum(i,len(s.x)-1)],np.inf)
    def A(s,x): return np.interp(x,s.hx,s.hc)
    def price(s,x): 
        i=np.searchsorted(s.hx,np.asarray(x)-1e-9); return s.hc[np.minimum(i,len(s.hx)-1)]
SHOW=(1,2,4,8,16)
for name in ('market',):
    info={s['name']:s for s in json.load(open(f'{R}/research/experiments/combat_power_hard_budget/results/bound/{name}.json'))}
    fr={}
    for f in('dps','support'):
        for l in open(f'fr_{f}.jsonl'): r=json.loads(l); fr[r['name']]=r
    gem=collections.defaultdict(dict)
    for l in open(f'{R}/research/experiments/combat_power_hard_budget/results/bound/{name}.jsonl'):
        if '"budget":1000000000000.0' not in l: continue
        r=json.loads(l)
        k=r['policy'].split(' ')
        if k[0].startswith('price') and k[1]=='gems' : gem[r['name']][int(k[0][5:]),r['play']]=(r['gem_gold'],r['gem_pct'])
    rows=collections.defaultdict(list); sd=[]
    for n,s in info.items():
        h=pareto(zip(fr[n]['gold'],fr[n]['pct']))
        st=St(pareto([(a+c,b+d) for a,b in h for c,d in goods(s['goods'])]))
        for X in SHOW:
            xs=X+np.linspace(-.2,.2,9)
            for x in xs:
                if x>st.x[-1]: continue
                T,A,Pr=float(st.T(x)),float(st.A(x)),float(st.price(x))
                # gems first at price k, then the cheapest sure set for what is missing
                best=np.inf;low=0.
                for k in range(10):
                    z=np.array([gem[n][k,j] for j in range(8)]); 
                    best=min(best,(z[:,0]+np.where(z[:,1]>=x,0,st.T(np.maximum(x-z[:,1],0)))).mean())
                    G=g(k); V=(st.hx-st.hc/G).max()+(z[:,1]-z[:,0]/G).mean()
                    low=max(low,G*(x-V))
                rows[X].append((n,T,A,Pr,best,low))
        sd.append([np.std([gem[n][k,j][1] for j in range(8)],ddof=1) for k in range(10)])
    print('\n',name,'gem gain sd %CP by price, mean over accounts',np.round(np.mean(sd,0),2))
    print('X | accounts | mean T sure only | average-cost bound | overshoot gap % (pooled, median) | next price up % | with gems | gems saving % | gap to bound %')
    for X in SHOW:
        r=rows[X]; a=np.array([q[1:] for q in r]); T,A,Pr,B,L=a.T; m=T>1e4
        print(X,len({q[0] for q in r}),*(np.round(v/1e6,3) for v in (T.mean(),A.mean())),
          '|',round(100*(T.sum()/A.sum()-1),1),round(100*np.median((T/np.maximum(A,1))[m]-1),1),'| price',round(100*(Pr.sum()/T.sum()-1),1),round(100*np.median((Pr/np.maximum(T,1))[m]-1),1),
          '| gems',round(B.mean()/1e6,3),round(100*(1-B.sum()/T.sum()),1),'| bound',round(L.mean()/1e6,3),round(100*(B.sum()/L.sum()-1),1), 'median gap k',round(np.median(B-L)/1e3))
