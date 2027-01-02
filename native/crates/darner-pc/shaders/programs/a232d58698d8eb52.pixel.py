# caco.py K: caco de vidro reflete no maximo K vezes a luz que ha no lugar
import re,sys
K=float(sys.argv[1])
s=open('exp/a232d58698d8eb52.2.0.txt',errors='ignore').read(); s=s[s.index('target datalayout'):]
L=[]
def op(n,t): L.append(f'  %{n} = {t}')
def lum(n,r,g,b):
    op(n+'r',f'fmul float %{r}, 0x3FCB333340000000'); op(n+'g',f'fmul float %{g}, 0x3FE6E48E80000000'); op(n+'b',f'fmul float %{b}, 0x3FB2752540000000')
    op(n+'s',f'fadd float %{n}r, %{n}g'); op(n,f'fadd float %{n}s, %{n}b')
P=[('r',5202,4420,5413,4444,5416,5392),('g',5204,4422,5414,4443,5418,5393),('b',5203,4421,5415,4442,5420,5394)]
for c,a,l,*_ in P: op('sky_'+c,f'fsub float %{a}, %{l}')
lum('had','sky_r','sky_g','sky_b'); lum('here','5413','5414','5415'); lum('mirror','4444','4443','4442')
op('gain','fmul float %5217, %5390'); op('hads2','fmul float %had, %gain')
op('most1','fmul float %here, %mirror'); op('most2','fmul float %most1, %5379'); op('most',f'fmul float %most2, {K:e}')
op('over','fcmp fast ogt float %hads2, %most'); op('part','fdiv float %most, %hads2'); op('keep','select i1 %over, float %part, float 1.0')
for c,a,l,*_ in P:
    op('k_'+c,f'fmul float %sky_{c}, %keep'); op('t_'+c,f'fadd float %k_{c}, %{l}'); op('o_'+c,f'fmul float %t_{c}, %gain')
m=re.search(r'(?m)^  %5416 = .*$',s); s=s.replace(m.group(0),'\n'.join(L)+'\n'+m.group(0))
for c,*_,v,o in P:
    m=re.search(rf'(?m)^  %{v} = .*$',s); assert f'%{o}' in m.group(0),m.group(0); s=s.replace(m.group(0),m.group(0).replace(f'%{o}',f'%o_{c}'))
open('exp/caco_novo.ll','w').write(s)
