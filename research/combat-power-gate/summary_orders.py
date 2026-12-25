"""gate_sum.py <orders.txt>: pooled gold by infusion level, against `gems first`"""
import json,sys,statistics as st
R=[json.loads(l) for l in open(sys.argv[1]) if l.startswith('{')]
AT=R[0]['at']; inf=float('inf')
f=lambda x: inf if x is None else x
print(len(R),'cases')
def rows(rs,title):
    print('\n##',title,len(rs))
    base='gems first'
    print('%-16s'%'need',*['%8.1f'%a for a in AT])
    for i in [0]:
        ok=[[r for r in rs if f(r['gold']['sure'][j])<inf] for j in range(len(AT))]
    print('%-16s'%'cases',*['%8d'%len(o) for o in ok])
    print('%-16s'%'mean gold k',*['%8.0f'%(sum(f(r['gold'][base][j]) for r in ok[j])/max(1,len(ok[j]))/1e3) for j in range(len(AT))])
    for k in rs[0]['gold']:
        if k==base: continue
        v=[]
        for j in range(len(AT)):
            b=sum(f(r['gold'][base][j]) for r in ok[j]); x=sum(f(r['gold'][k][j]) for r in ok[j])
            v.append(100*(x/b-1) if b else 0)
        print('%-16s'%k,*['%+7.1f%%'%x for x in v])
for g in (0,1e6,3e6):
    rs=[r for r in R if r['grown']==g]
    if rs: rows(rs,f'infused to {g/1e6}M, all')
    for role in('Dps','Support'):
        q=[r for r in rs if r['role']==role]
        if q: rows(q,f'infused to {g/1e6}M, {role}')
for g in (0,1e6,3e6):
  for s in ['nothing','western','western rich','double','lopsided']:
    q=[r for r in R if r['grown']==g and r['stock']==s]
    if q: rows(q,f'infused to {g/1e6}M, stock {s}')
print('\nplayed against planned')
for g in (0,1e6,3e6):
  for k in (0,1):
    for cores in (0,1):
      q=[r['played'][k] for r in R if r['grown']==g and (r['stock'] in('double','lopsided'))==bool(cores) and r['played'][k][2] is not None and r['played'][k][1] is not None]
      if q:
        a=sum(x[1] for x in q); b=sum(x[2] for x in q); se=sum(x[3]**2 for x in q)**.5
        print(g/1e6,'need',q[0][0],'cores' if cores else 'none ',len(q),'planned %.0fk paid %+.2f%% +- %.2f%%'%(a/len(q)/1e3,100*(b/a-1),100*se/a))
