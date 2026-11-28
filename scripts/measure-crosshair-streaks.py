#!/usr/bin/env python3
"""Measures the two long thin streaks of the Skill screen in footage frames and prints their angles and
intersection (data/measured/reference-frames.json, measured.skill.crosshair_streaks).
Method: thin bright ridge mask (brightness minus its 11x11 local mean above 28, white-blob density below 0.3, party
column, top 14 rows, text areas and everything below y 470 excluded), Hough over angles 30-70 and 110-160 degrees at
0.5 degree steps, total-least-squares refit of inliers within 1.5 px, intersection of the two strongest lines.
Usage: measure-crosshair-streaks.py FRAME_NUMBER...   (frames dir: $P3R_FRAMES or the r2 ground-truth frames)"""
import os, sys
import numpy as np
from PIL import Image

F = os.path.expanduser(os.environ.get("P3R_FRAMES", "~/.local/state/agent-artifacts/p3r-re/2026-11/r2/ground-truth/4d6x1CIgLSc/frames")) + "/%06d.png"


def box(a,k):
    p=k//2; ap=np.pad(a.astype(np.float32),p); c=np.cumsum(np.cumsum(ap,0),1); c=np.pad(c,((1,0),(1,0)))
    h,w=a.shape; return (c[k:k+h,k:k+w]-c[:h,k:k+w]-c[k:k+h,:w]+c[:h,:w])

def ridge(n, thr=28):
    im=np.asarray(Image.open(F%n).convert("RGB")).astype(np.float32)
    g=im.mean(axis=2)
    local=box(g,11)/121.0
    white=(im.min(axis=2)>=200); dens=box(white,11)/121.0
    m=((g-local)>thr)&(dens<0.3)
    m[:, :575]=False; m[:60,:]=m[:60,:]; m[660:,:]=False; m[:, 1100:]=False
    return m

def hough_lines(m, k=2, min_len=60):
    ys,xs=np.nonzero(m)
    pts=np.stack([xs,ys],1).astype(np.float32)
    a_deg=np.arange(0,180,0.5); a_deg=a_deg[((a_deg>=30)&(a_deg<=70))|((a_deg>=110)&(a_deg<=160))]; angs=np.deg2rad(a_deg)
    cos,sin=np.cos(angs),np.sin(angs)
    out=[]; alive=np.ones(len(pts),bool)
    for _ in range(k):
        P=pts[alive]
        rho=(P[:,0:1]*cos[None,:]+P[:,1:2]*sin[None,:])
        R=np.round(rho).astype(int); R-=R.min()
        acc=np.zeros((R.max()+1,len(angs)),np.int32)
        for j in range(len(angs)):
            acc[:,j]=np.bincount(R[:,j],minlength=acc.shape[0])
        # smooth over +-1 rho
        acc2=acc+np.roll(acc,1,0)+np.roll(acc,-1,0)
        i,j=np.unravel_index(acc2.argmax(),acc2.shape)
        if acc2[i,j]<min_len: break
        rho0=i+rho.min() if False else None
        # refine: take inliers (distance<1.5) and total-least-squares fit
        th=angs[j]; r=(R[:,j]==i)|(R[:,j]==i-1)|(R[:,j]==i+1)
        sel=np.nonzero(alive)[0][r]
        Q=pts[sel]; c=Q.mean(0); u,s,vt=np.linalg.svd(Q-c,full_matrices=False); d=vt[0]
        # inliers to fitted line
        dist=np.abs((pts-c)@np.array([-d[1],d[0]]))
        inl=(dist<1.5)&alive
        Q=pts[inl]; c=Q.mean(0); u,s,vt=np.linalg.svd(Q-c,full_matrices=False); d=vt[0]
        out.append((c,d,int(inl.sum())))
        alive&=~(np.abs((pts-c)@np.array([-d[1],d[0]]))<4)
    return out
def inter(l1,l2):
    (c1,d1,_),(c2,d2,_)=l1,l2
    A=np.array([d1,-d2]).T
    if abs(np.linalg.det(A))<1e-3: return None
    t=np.linalg.solve(A,c2-c1); return c1+t[0]*d1
def main():
    for n in map(int,sys.argv[1:]):
        m=ridge(n,28)
        m[470:,:]=False; m[:14,:]=False
        m[:, :600]=m[:, :600]   
        # drop text area of skill list
        m[95:175,760:1100]=False; m[415:,830:]=False
        L=hough_lines(m,3)
        ang=[float(np.degrees(np.arctan2(d[1],d[0]))%180) for c,d,_ in L]
        x=inter(L[0],L[1]) if len(L)>=2 else None
        print(n,[(round(a,1),k) for a,(c,d,k) in zip(ang,L)], None if x is None else np.round(x,1))

if __name__ == "__main__":
    main()
