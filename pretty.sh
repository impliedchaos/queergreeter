#!/usr/bin/bash
# pretty colors go swoosh

OUTPUT=/tmp/pretty.$$

gcc -O2 --std=gnu89 -w -x c - -lm -o $OUTPUT << 'EOF'
#include <math.h>
#define L(m)for(j=m;j<H-m;j++)for(i=m,k=j*W+m;i<W-m;i++,k++)
#define K(v)(v<0?0:v>1?255:(int)(v*255))
#define R(a,b)(rand()/2147483648.*(b)+(a))
#define U F[0]
#define V F[1]
#define A F[2]
#define T F[3]
#define P F[4]
#define D F[5]
#define C F[6]
double F[13][524288],x,y,f,h,Q[3],S[6][6],tm,*r;
int W,H,i,j,k,q,t,n,e,z,a,m;
long O[262144],g;
unsigned short Z[4];
b(o,s)double*o;{int i;double m=s==2?-1:1,n=s==1?-1:1;
for(i=0;i<W;i++)o[i]=m*o[i+W],o[W*H-W+i]=m*o[W*H-2*W+i];
for(i=0;i<H;i++)o[i*W]=n*o[i*W+1],o[i*W+W-1]=n*o[i*W+W-2];}
d(o,s,m,X,Y)double*o,*s,*X,*Y;{
L(1){x=i-X[k];y=j-Y[k];
x=x<.001?.001:x>W-1.001?W-1.001:x;
y=y<.001?.001:y>H-1.001?H-1.001:y;
q=x;e=y;x-=q;y-=e;q+=e*W;
o[k]=(1-y)*((1-x)*s[q]+x*s[q+1])+y*((1-x)*s[q+W]+x*s[q+W+1]);}
b(o,m);}
p(){L(1){D[k]=-.5*(U[k+1]-U[k-1]+V[k+W]-V[k-W]);P[k]=0;}
b(D,0);b(P,0);
for(t=20;t--;b(P,0))L(1)P[k]=(D[k]+P[k-1]+P[k+1]+P[k-W]+P[k+W])*.25;
L(1){U[k]-=.5*(P[k+1]-P[k-1]);V[k]-=.5*(P[k+W]-P[k-W]);}
b(U,1);b(V,2);}
u(){L(1)C[k]=.5*(V[k+1]-V[k-1]-U[k+W]+U[k-W]);
L(2){x=.5*(fabs(C[k+1])-fabs(C[k-1]));y=.5*(fabs(C[k+W])-fabs(C[k-W]));
f=hypot(x,y)+1e-5;U[k]+=y/f*C[k]*1.2;V[k]-=x/f*C[k]*1.2;}
p();memcpy(A,U,8*W*H);memcpy(T,V,8*W*H);d(U,A,1,A,T);d(V,T,2,A,T);p();
for(t=0;t<3;t++){d(F[10+t],F[7+t],0,U,V);
for(k=W*H;k--;)F[7+t][k]=F[10+t][k]*.992;}}
l(x,y,a,b)double x,y,a,b;{double s=W*.04,w;s=s<2?2:s;h+=.004;h-=(int)h;
for(t=3;t--;){f=fabs(fmod(h*6+"\0\4\2"[t],6)-3)-1;Q[t]=f<0?0:f>1?1:f;}
for(j=0;j<H;j++)for(i=0;i<W;i++)if(fabs(i-x)<2*s+1&&fabs(j-y)<2*s+1){
k=j*W+i;w=exp(-((i-x)*(i-x)+(j-y)*(j-y))/s/s);U[k]+=a*w;V[k]+=b*w;
for(t=3;t--;)F[7+t][k]+=Q[t]*w*.6;}}
o(k){return K(F[7][k])<<16|K(F[8][k])<<8|K(F[9][k]);}
E(){write(1,"\e[?25h\e[?1049l",14);_exit(0);}
main(){srand(getpid());signal(2,E);signal(15,E);signal(1,E);
printf("\e[?1049h\e[?25l");
for(;;usleep(33333)){
ioctl(1,21523,Z);
if(Z[1]!=W||Z[0]*2!=H){W=Z[1];H=Z[0]*2;memset(F,0,sizeof F);
memset(O,0,sizeof O);n=0;printf("\e[2J");}
tm-=1./30;if(tm<0){tm=R(.4,3.2);if(n<6){r=S[n++];r[0]=R(0,W);r[1]=R(0,H);
r[2]=R(0,6.283);r[3]=R(-2,4);r[4]=R(.1,1.1)*W;r[5]=R(.2,2.3);}}
for(a=0;a<n;){r=S[a];x=cos(r[2])*r[4]/30;y=sin(r[2])*r[4]/30;
l(r[0],r[1],x*2,y*2);r[0]+=x;r[1]+=y;r[2]+=r[3]/30;r[5]-=1./30;
if(r[5]<0||r[0]<0||r[0]>=W||r[1]<0||r[1]>=H)memcpy(r,S[--n],48);
else a++;}
u();
for(j=0;j<H;j+=2)for(i=0;i<W;i++){k=j*W+i;e=o(k);z=o(k+W);g=(long)e<<24|z;
if(g-O[m=j/2*W+i]){O[m]=g;
printf("\e[%d;%dH\e[38;2;%d;%d;%d;48;2;%d;%d;%dm▀",j/2+1,i+1,
e>>16,e>>8&255,e&255,z>>16,z>>8&255,z&255);}}
fflush(0);}}
EOF

if [[ -x $OUTPUT ]]; then
   $OUTPUT  # Ctrl-C to exit
   rm $OUTPUT
fi
