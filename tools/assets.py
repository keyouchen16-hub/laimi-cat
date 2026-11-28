"""由 typing_cat.png 生成分层素材：去白边、身体/尾巴/前腿拆层、闭眼贴片。"""
import numpy as np, cv2
from PIL import Image, ImageDraw
D='dist/'
src=np.array(Image.open(D+'typing_cat_src.png').convert('RGBA')).astype(np.float32)
H,W=src.shape[:2]

def defringe(a):
    """去掉抠图留下的白色毛边：收紧 alpha，边缘颜色用内部颜色外推。"""
    rgb,al=a[:,:,:3],a[:,:,3]/255.
    al=np.clip((al-0.35)/0.6,0,1)                      # 收紧半透明边
    solid=(al>0.98).astype(np.float32)
    # 用"实心像素"的颜色向外扩散，替换边缘颜色（去掉白边）
    num=cv2.GaussianBlur(rgb*solid[...,None],(0,0),3.0);den=cv2.GaussianBlur(solid,(0,0),3.0)[...,None]
    bleed=num/np.maximum(den,1e-4)
    edge=(al<0.98)[...,None]
    rgb=np.where(edge&(den>1e-3),bleed,rgb)
    # 亮色边缘再压暗一点，贴近描边色
    lum=rgb.mean(2,keepdims=True)
    rgb=np.where(edge&(lum>135),rgb*0.35,rgb)
    # 描边外侧残留的白点：靠近透明区、又挨着黑描边的亮像素 → 删掉
    lum2=rgb.mean(2)
    for _ in range(3):
        transp=(al<0.5).astype(np.uint8)
        near_t=cv2.dilate(transp,np.ones((3,3),np.uint8))>0
        dark=((lum2<70)&(al>0.5)).astype(np.uint8)
        near_d=cv2.dilate(dark,np.ones((5,5),np.uint8))>0
        kill=near_t&near_d&(lum2>95)&(al>0)
        al=np.where(kill,0,al)
    al=cv2.GaussianBlur(al.astype(np.float32),(0,0),0.6)*(al>0)+0
    out=np.dstack([rgb,al*255]);return np.clip(out,0,255)
im=defringe(src)
Image.fromarray(im.astype(np.uint8)).save(D+'typing_cat.png')

yy,xx=np.mgrid[0:H,0:W]
def save(arr,name):Image.fromarray(np.clip(arr,0,255).astype(np.uint8)).save(D+name)

# ---- 尾巴 ----
tm=(xx>=448)&(yy>=360)
tail=np.zeros_like(im);tail[tm]=im[tm];save(tail,'cat_tail.png')
body=im.copy();body[tm&(xx>=458)]=0

# ---- 前腿（从键盘上沿 YCUT 往下） ----
YCUT=468
def poly_mask(pts):
    m=Image.new('L',(W,H),0);ImageDraw.Draw(m).polygon([(40+x/3,420+y/3) for x,y in pts],fill=255)
    m=np.array(m).astype(np.float32)/255.;m[:YCUT-14,:]=0
    m=cv2.GaussianBlur(m,(0,0),0.8)
    # 上沿 14px 渐隐，抬爪时和身体融在一起
    fade=np.clip((yy-(YCUT-14))/14.,0,1);return m*fade
LEGS={'L':[(265,0),(250,110),(190,260),(95,290),(55,340),(48,420),(80,462),(160,487),(262,468),(332,422),(372,345),(402,280),(422,190),(432,100),(425,0)],
      'R':[(520,120),(600,175),(592,240),(545,320),(472,385),(420,408),(398,450),(408,522),(450,565),(540,590),(645,590),(705,568),(728,510),(722,440),(702,380),(692,300),(682,200),(655,120)]}
for k,pts in LEGS.items():
    m=poly_mask(pts);leg=im.copy();leg[:,:,3]*=m;save(leg,f'leg_{k}.png')
save(body,'cat_body.png')

# ---- 闭眼贴片 ----
EY=[(162.5,173.5,23,23,(-4,-52)),(247.5,183.5,26,23,(6,-55))]
rgb=im[:,:,:3]
mask=np.zeros((H,W),np.uint8)
for cx,cy,rx,ry,_ in EY: cv2.ellipse(mask,(int(round(cx)),int(round(cy))),(rx+7,ry+7),0,0,360,255,-1)
base=cv2.GaussianBlur(cv2.inpaint(rgb.astype(np.uint8),mask,15,cv2.INPAINT_NS).astype(np.float32),(0,0),3)
hp=rgb-cv2.GaussianBlur(rgb,(0,0),3);res=base.copy()
for cx,cy,rx,ry,(dx,dy) in EY:
    m=np.zeros((H,W),np.uint8);cv2.ellipse(m,(int(round(cx)),int(round(cy))),(rx+7,ry+7),0,0,360,1,-1)
    ys,xs=np.nonzero(m);res[ys,xs]+=0.7*hp[np.clip(ys+dy,0,H-1),np.clip(xs+dx,0,W-1)]
out=np.zeros((H,W,4),np.float32);out[:,:,:3]=res
out[:,:,3]=np.clip(cv2.GaussianBlur((mask>0).astype(np.float32)*255,(0,0),2.2)*1.15,0,255)
oi=Image.fromarray(np.clip(out,0,255).astype(np.uint8));d=ImageDraw.Draw(oi)
for cx,cy,rx,ry,_ in EY:
    pts=[(cx-rx*0.9+2*rx*0.9*t/24, cy+3+(1-((t-12)/12)**2)*ry*0.30) for t in range(25)]
    d.line(pts,fill=(30,20,12,255),width=4,joint='curve');d.line([pts[0],(pts[0][0]-3,pts[0][1]-2)],fill=(30,20,12,255),width=3)
oi.save(D+'eyes_closed.png')
print('ok')
