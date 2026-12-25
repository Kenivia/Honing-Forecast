# Fits the agent's turn split (agent.rs RATES): lobby joins seen per watched minute by UTC hour, per region, as a
# Poisson log-linear fit with two daily harmonics to each turn since T0 (joins in lobbies first read 90 s or more into
# the turn), then plots the fit and each 65-min pair's split. Turns are taken from the upload names (28-min turns);
# agents since 2026-12-21 keep them in `turn`. Usage: python turn_rates.py [out.png]
import sqlite3,collections,datetime,sys,numpy as np
import pathlib
DB=(pathlib.Path(__file__).resolve().parents[2]/'ignored/market/lobbies/merged.sqlite').as_posix()
c=sqlite3.connect(f'file:{DB}?mode=ro',uri=True)
T0=int(datetime.datetime(2026,12,10,tzinfo=datetime.timezone.utc).timestamp()*1000)
fs=c.execute("select region,name from file where machine='borry-laptop' and name like 'lobbies_%'").fetchall()
ends=sorted((int(datetime.datetime.strptime(n[12:27],'%Y%m%d-%H%M%S').replace(tzinfo=datetime.timezone.utc).timestamp()*1000),r) for r,n in fs)
turns=[]
for (pe,_),(e,r) in zip(ends,ends[1:]):
    s=max(pe,e-28*60000)
    if e>T0 and e-s>10*60000: turns.append((r,s,e))
first={}
for r,lb,ms in c.execute("select region,lobby,min(ms) from seen where ms>? group by region,lobby",(T0-3600000,)):
    first[(r,lb)]=ms
pairs=c.execute("select region,lobby,count(distinct name) from seen where ms>? group by region,lobby",(T0-3600000,)).fetchall()
import bisect
byreg=collections.defaultdict(list)
for r,lb,n in pairs: byreg[r].append((first[(r,lb)],n))
for r in byreg: byreg[r].sort()
out=[]
SKIP=90000
for r,s,e in turns:
    l=byreg[r];ks=[x[0] for x in l]
    i=bisect.bisect_left(ks,s+SKIP);j=bisect.bisect_right(ks,e)
    n=sum(x[1] for x in l[i:j])
    mid=(s+e)/2/3600000%24
    out.append((r,mid,n,(e-s-SKIP)/60000))
import matplotlib
matplotlib.use('Agg');import matplotlib.pyplot as plt
K=2;PAIR=65;MIN=5
def X(h):
    h=np.asarray(h,float);w=2*np.pi*h/24
    return np.column_stack([np.ones_like(h)]+[f(k*w) for k in range(1,K+1) for f in (np.cos,np.sin)])
coef={}
for r in ['NAE','EUC']:
    d=[o for o in out if o[0]==r];h=np.array([o[1] for o in d]);y=np.array([o[2] for o in d],float);e=np.array([o[3] for o in d])
    A=X(h);b=np.zeros(A.shape[1]);b[0]=np.log(y.sum()/e.sum())
    for _ in range(50):  # Poisson IRLS with exposure
        mu=e*np.exp(A@b);z=A@b+(y-mu)/mu;W=mu
        b=np.linalg.solve(A.T@(A*W[:,None])+1e-6*np.eye(len(b)),A.T@(W*z))
    coef[r]=b.tolist()
print('RATES for agent.rs:');[print(f'    ("{r}", [{", ".join(f"{x:.4f}" for x in coef[r])}]),') for r in coef]
hh=np.linspace(0,24,481)
rate={r:np.exp(X(hh)@np.array(coef[r])) for r in coef}
share=rate['NAE']/(rate['NAE']+rate['EUC'])
nae=np.clip(np.round(PAIR*share),MIN,PAIR-MIN);euc=PAIR-nae
C={'NAE':'#257de0','EUC':'#f47230'};T1,T2='#191919','#666666'
fig,(a1,a2)=plt.subplots(2,1,figsize=(9,7.2),sharex=True,gridspec_kw={'height_ratios':[3,2]})
for r in ['NAE','EUC']:
    hb=collections.defaultdict(lambda:[0,0])
    for rr,m,n,mins in out:
        if rr==r:hb[int(m)][0]+=n;hb[int(m)][1]+=mins
    xs=sorted(hb);a1.scatter([x+.5 for x in xs],[hb[x][0]/hb[x][1] for x in xs],s=36,color=C[r],alpha=.45,edgecolors='white',linewidths=1.5,zorder=3)
    a1.plot(hh,rate[r],color=C[r],lw=2,zorder=4)
    i=np.argmax(rate[r]);a1.annotate(f'{r} fit',(hh[i],rate[r][i]),xytext=(0,8),textcoords='offset points',ha='center',color=T1,fontsize=10)
a1.set_ylabel('joins seen per watched minute',color=T2);a1.set_title('Lobby joins by UTC hour, 2026-12-10 to 12-21 (dots: hourly means of ~200 turns per region)',fontsize=10.5,color=T1,loc='left')
a2.plot(hh,nae,color=C['NAE'],lw=2,drawstyle='steps-mid');a2.plot(hh,euc,color=C['EUC'],lw=2,drawstyle='steps-mid')
a2.text(0.3,nae[6]+2,'NAE turn',color=T1,fontsize=10);a2.text(0.3,euc[6]+2,'EUC turn',color=T1,fontsize=10)
a2.axhline(MIN,color='#bbbbbb',lw=1,ls=':');a2.text(23.7,MIN+1,'5 min floor',ha='right',color=T2,fontsize=9)
a2.set_ylabel(f'minutes of each {PAIR}-min pair',color=T2);a2.set_xlabel('UTC hour (pair midpoint)',color=T2);a2.set_ylim(0,PAIR)
a2.set_xticks(range(0,25,3));a2.set_xlim(0,24)
for a in (a1,a2):
    a.grid(axis='y',color='#e6e6e6',lw=.8);[a.spines[s].set_visible(False) for s in ('top','right')]
    a.tick_params(colors=T2);[a.spines[s].set_color('#cccccc') for s in ('left','bottom')]
fig.tight_layout();fig.savefig(sys.argv[1] if len(sys.argv)>1 else 'lobby_curves.png',dpi=130)
