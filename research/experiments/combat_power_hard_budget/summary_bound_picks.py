"""Which losses summary_bound.py's come from, and what choosing G among a few by plays under the budget leaves
(README, "Following one price").  python summary_bound_picks.py
"two": up or then; "near": also the two prices above up; "all": all ten too. Picked on half the plays, scored on the rest."""
import numpy as np
import summary_bound as m

for f in ('flat3','market'):
    all_,ten=m.load(f'results/bound/{f}.json',[f'results/bound/{f}.jsonl'])
    rows=[]
    for s in all_:
        for b in m.SHOW:
            r=m.plain(s,b,ten[s.name])
            if r['capped']: continue
            fit=r['k']; h=s.at['gems first',b][1]
            c={'up':s.at[f'price{fit+1} gems first',b][1],'then':s.at[f'price{fit} then gems first',b][1]}
            for k in range(10): c[k]=s.at[f'price{k} gems first',b][1]
            def pick(keys):   # picked on half the plays, scored on the rest
                out=[]
                for a,z in ((slice(0,4),slice(4,8)),(slice(4,8),slice(0,4))):
                    k=max(keys,key=lambda k:c[k][a].mean()); out.append((h[z]-c[k][z]).mean())
                return np.mean(out)
            r['two']=pick(['up','then']); r['near']=pick(['up','then']+[k for k in (fit+2,fit+3) if k<10]); r['all']=pick(list(c))
            tu=np.mean([bin(int(x)&ten[s.name]).count('1') for x in s.at[f'price{fit+1} gems first',b][3]])
            r['tu']=tu; r['ten']=bool(ten[s.name]); r['luck up']=(s.free[fit+1][1]-c['up']).mean()
            rows.append(r)
    A=lambda k,rs=rows:np.array([r[k] for r in rs],float)
    print('##',f,len(rows),'cells')
    for b in m.SHOW:
        rs=[r for r in rows if r['b']==b]
        print(b,len(rs),'hard %.2f'%A('hard',rs).mean(),*(f"{k} {A(k,rs).mean():.3f} ({100*A(k,rs).mean()/A('hard',rs).mean():.1f}%)" for k in('loss up','loss then','two','near','all','bound up','bound hard','luck')))
    up=A('loss up'); print('up quantiles 50/75/90/95/100',np.quantile(up,[.5,.75,.9,.95,1]).round(3),'share over .1/.5',(up>.1).mean().round(3),(up>.5).mean().round(3), 'top tenth of cells hold',np.sort(up)[-len(up)//10:].sum()/up.sum())
    for q in('two','near','all'): x=A(q); print(q,np.quantile(x,[.5,.75,.9,.95,1]).round(3),(x>.1).mean().round(3))
    for lab,sel in(('no lv10 in reach (neither buys)',lambda r:r['ten'] and max(r['tens hard'],r['tu'])<.01),('same number',lambda r:max(r['tens hard'],r['tu'])>=.01 and abs(r['tens hard']-r['tu'])<.25),('G buys fewer',lambda r:r['tu']<r['tens hard']-.25),('G buys more',lambda r:r['tu']>r['tens hard']+.25),('none for sale',lambda r:not r['ten'])):
        rs=[r for r in rows if sel(r)]
        if rs: x=A('loss up',rs); print(lab,len(rs),'loss up',m.mean_se(x),'worst %.2f'%x.max(),'near',m.mean_se(A('near',rs)))
    x=A('bound up'); 
    print('corr up',np.corrcoef(x,up)[0,1].round(2),[(e,int((x<e).sum()),round(up[x<e].max(),3),int((up[x<e]>.1).sum())) for e in(.05,.1,.2,.4)])
    for r in sorted(rows,key=lambda r:-r['loss up'])[:8]: print(r['name'],r['b'],'k',r['k'],'hard %.2f loss up %.2f then %.2f near %.2f tens hard %.1f up %.1f'%(r['hard'],r['loss up'],r['loss then'],r['near'],r['tens hard'],r['tu']))
