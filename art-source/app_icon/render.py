"""Draw the broken moon of the app icon in Blender, on a clear background.

Run: pip install bpy==5.3.1 numpy, then python3 art-source/app_icon/render.py
It writes moon.png beside this file, in about a minute. Then run make.py.
"""
import math
import random
import sys
from pathlib import Path

import bpy  # first: it brings bmesh and mathutils
import bmesh
from mathutils import Vector
from mathutils import noise as N

OUT = Path(__file__).with_name("moon.png")
bpy.ops.wm.read_factory_settings(use_empty=True)
sc = bpy.context.scene


def lin(h):
    h=h.lstrip('#'); c=[int(h[i:i+2],16)/255 for i in(0,2,4)]
    return tuple(x/12.92 if x<=.04045 else((x+.055)/1.055)**2.4 for x in c)+(1,)


class NT:
    def __init__(s,name):
        s.m=bpy.data.materials.new(name); s.m.use_nodes=True; s.n=s.m.node_tree.nodes; s.l=s.m.node_tree.links; s.b=s.n['Principled BSDF']
    def add(s,t,**k):
        x=s.n.new('ShaderNode'+t)
        for a,v in k.items(): setattr(x,a,v)
        return x
    def link(s,a,b): s.l.new(a,b)
    def math(s,op,a,b=None,c=None,clamp=False):
        x=s.add('Math',operation=op,use_clamp=clamp)
        for i,v in enumerate((a,b,c)):
            if v is None: continue
            if isinstance(v,(int,float)): x.inputs[i].default_value=v
            else: s.link(v,x.inputs[i])
        return x.outputs[0]
    def mix(s,f,a,b,bl='MIX'):
        x=s.add('Mix',data_type='RGBA',blend_type=bl)
        for i,v in((0,f),(6,a),(7,b)):
            if isinstance(v,(int,float)): x.inputs[i].default_value=v
            elif isinstance(v,tuple): x.inputs[i].default_value=v
            else: s.link(v,x.inputs[i])
        return x.outputs[2]


def mesh(name,v,f,m,smooth=False):
    me=bpy.data.meshes.new(name); me.from_pydata(v,[],f); me.materials.append(m)
    if smooth:
        for p in me.polygons: p.use_smooth=True
    o=bpy.data.objects.new(name,me); sc.collection.objects.link(o); return o


def light(x,y,z,col,e,r=.6):
    l=bpy.data.lights.new('l','POINT'); l.color=lin(col)[:3]; l.energy=e; l.shadow_soft_size=r; o=bpy.data.objects.new('l',l); o.location=(x,y,z); sc.collection.objects.link(o)


def sun(col,e,d,ang=.03):
    su=bpy.data.lights.new('sun','SUN'); su.color=lin(col)[:3]; su.energy=e; su.angle=ang
    so=bpy.data.objects.new('sun',su); so.rotation_euler=Vector(d).to_track_quat('-Z','Y').to_euler(); sc.collection.objects.link(so)


def cam(loc,tgt,fov=None,ortho=None):
    c=bpy.data.cameras.new('c'); co=bpy.data.objects.new('c',c); sc.collection.objects.link(co); sc.camera=co
    co.location=loc; co.rotation_euler=(Vector(tgt)-Vector(loc)).to_track_quat('-Z','Y').to_euler(); c.sensor_fit='VERTICAL'; c.clip_end=5000
    if ortho: c.type='ORTHO'; c.ortho_scale=ortho
    else: c.angle=math.radians(fov)
    return co


def rockmat(name,a,b,scale=1.2,bump=.6):
    t=NT(name); n=t.add('TexNoise'); n.inputs['Scale'].default_value=scale; n.inputs['Detail'].default_value=8
    g=t.add('NewGeometry'); t.link(g.outputs['Position'],n.inputs[0]); t.link(t.mix(n.outputs[0],lin(a),lin(b)),t.b.inputs['Base Color']); t.b.inputs['Roughness'].default_value=.85
    bp=t.add('Bump'); bp.inputs['Strength'].default_value=bump; bp.inputs['Distance'].default_value=.4; t.link(n.outputs[0],bp.inputs['Height']); t.link(bp.outputs[0],t.b.inputs['Normal']); return t


def moltenmat(name,scale=1.0,k=6,crust=.5,pos='Position'):
    """dark crust with glowing cracks, hotter towards the heart"""
    t=NT(name); g=t.add('NewGeometry'); tc=t.add('TexCoord'); P_=tc.outputs['Object']
    d=t.add('TexNoise'); d.inputs['Scale'].default_value=scale*1.3; d.inputs['Detail'].default_value=3; t.link(P_,d.inputs[0])
    vm=t.add('VectorMath',operation='SCALE'); t.link(d.outputs[1],vm.inputs[0]); vm.inputs['Scale'].default_value=.5/scale
    va=t.add('VectorMath',operation='ADD'); t.link(P_,va.inputs[0]); t.link(vm.outputs[0],va.inputs[1])
    v=t.add('TexVoronoi',feature='DISTANCE_TO_EDGE'); v.inputs['Scale'].default_value=scale; t.link(va.outputs[0],v.inputs[0])
    m=t.add('MapRange'); m.inputs[1].default_value=.02; m.inputs[2].default_value=crust; m.inputs[3].default_value=1; m.inputs[4].default_value=0; t.link(v.outputs[0],m.inputs[0])
    cr=t.add('ValToRGB'); e=cr.color_ramp.elements; e[0].position=0; e[0].color=(0,0,0,1); e[1].position=1; e[1].color=lin('#fff0b8')
    for p,c in((.30,'#4a0c04'),(.55,'#e8380c'),(.80,'#ff8a1f')): e.new(p).color=lin(c)
    t.link(m.outputs[0],cr.inputs[0]); t.link(cr.outputs[0],t.b.inputs['Emission Color']); t.b.inputs['Emission Strength'].default_value=k
    t.b.inputs['Base Color'].default_value=lin('#1d1517'); t.b.inputs['Roughness'].default_value=.7
    bp=t.add('Bump'); bp.inputs['Strength'].default_value=.8; bp.inputs['Distance'].default_value=.25; t.link(v.outputs[0],bp.inputs['Height']); t.link(bp.outputs[0],t.b.inputs['Normal']); return t.m


def chunk(loc,r,mat,seed=0,flat=True,st=(1,1,1)):
    bm=bmesh.new(); bmesh.ops.create_icosphere(bm,subdivisions=5 if not flat else 4,radius=1)
    rr=random.Random(seed)
    for _ in range(16):
        n=Vector((rr.gauss(0,1),rr.gauss(0,1),rr.gauss(0,1))).normalized(); dd=rr.uniform(.72,.9)
        for v in bm.verts:
            q=v.co.dot(n)-dd
            if q>0: v.co-=n*q
    for v in bm.verts: v.co*=1+.05*N.noise(v.co*3+Vector((seed,0,0)))
    me=bpy.data.meshes.new('ck'); bm.to_mesh(me); me.materials.append(mat); o=bpy.data.objects.new('ck',me); sc.collection.objects.link(o); o.location=loc; o.scale=(r*st[0],r*st[1],r*st[2]); return o


def trail(base,dirv,L,r,k=1,layers=None):
    d=Vector(dirv).normalized(); base=Vector(base); q=d.to_track_quat('Z','Y')
    for(rr,ll,col,e,a)in(layers or((r*.62,L*.6,'#ffe08a',1.15*k,.95),(r*.98,L*.85,'#ff9a2a',1.1*k,.9),(r*1.3,L,'#f0421a',1.0*k,.75))):
        n=64;v=[];f=[];rows=24
        for i in range(rows+1):
            t=i/rows; rad=rr*(1-t)**.8*min(1,.62+t*4)
            for j in range(n):
                an=2*math.pi*j/n; v.append(base+q@Vector((rad*math.cos(an),rad*math.sin(an),t*ll)))
        for i in range(rows):
            for j in range(n): f.append((i*n+j,i*n+(j+1)%n,(i+1)*n+(j+1)%n,(i+1)*n+j))
        t_=NT('st'); t_.b.inputs['Base Color'].default_value=(0,0,0,1); t_.b.inputs['Specular IOR Level'].default_value=0; t_.b.inputs['Emission Color'].default_value=lin(col); t_.b.inputs['Emission Strength'].default_value=e
        cz=t_.add('VertexColor'); cz.layer_name='A'; lw=t_.add('LayerWeight'); lw.inputs[0].default_value=.5; t_.link(t_.math('MULTIPLY',t_.math('MULTIPLY',cz.outputs[0],a),t_.math('POWER',t_.math('SUBTRACT',1,lw.outputs[1]),1.1)),t_.b.inputs['Alpha'])
        o=mesh('streak',v,f,t_.m,True); at=o.data.color_attributes.new('A','FLOAT_COLOR','POINT')
        for i in range(rows+1):
            for j in range(n): g=(1-i/rows)**.7; at.data[i*n+j].color=(g,g,g,1)
        o.visible_shadow=False


def fracture(r,seeds,gap,mo,mi,centre=(0,0,0),weight=None):
    for i,s in enumerate(seeds):
        bm=bmesh.new(); bmesh.ops.create_icosphere(bm,subdivisions=6,radius=r)
        for v in bm.verts: v.co*=1+.018*N.noise(v.co*1.1)+.01*N.noise(v.co*3)
        for j,s2 in enumerate(seeds):
            if i==j: continue
            n=(s2-s).normalized(); mid=(s+s2)/2
            g=bm.verts[:]+bm.edges[:]+bm.faces[:]
            if not bm.verts: break
            res=bmesh.ops.bisect_plane(bm,geom=g,plane_co=mid,plane_no=n,clear_outer=True)
            ed=[e for e in res['geom_cut'] if isinstance(e,bmesh.types.BMEdge)]
            if ed:
                fs=bmesh.ops.holes_fill(bm,edges=ed)['faces']
                for f in fs: f.material_index=1
        if len(bm.verts)<8: continue
        me=bpy.data.meshes.new('sh'); bm.to_mesh(me); me.materials.append(mo); me.materials.append(mi); o=bpy.data.objects.new('sh',me); sc.collection.objects.link(o)
        o.location=Vector(centre)+gap(s)
        for p in me.polygons: p.use_smooth=p.material_index==0


def moon(centre,r,away,mscale=1,seed=8,spread=1):
    k_=r/5; t=rockmat('moon','#8a7a72','#d8ccbc',.55/k_,.9); inner=moltenmat('in',.55/k_,1.3,.75)
    rr=random.Random(seed); seeds=[]; away=Vector(away).normalized()
    while len(seeds)<14: seeds.append(Vector((rr.gauss(0,1),rr.gauss(0,1),rr.gauss(0,1))).normalized()*rr.uniform(2.4,4.4)*k_)
    for _ in range(26): seeds.append((away+Vector((rr.gauss(0,1),rr.gauss(0,1),rr.gauss(0,1)))*.42).normalized()*rr.uniform(3.4,5.1)*k_)
    jit={tuple(s):rr.uniform(.6,1.5) for s in seeds}
    def gap(s):
        q=max(0,s.normalized().dot(away)); return (s.normalized()*(.10+1.0*q**4)+away*(2.6*q**7)*jit[tuple(s)])*k_*spread
    fracture(r,seeds,gap,t.m,inner,centre)
    bpy.ops.mesh.primitive_uv_sphere_add(segments=64,ring_count=32,radius=3.7*k_,location=centre); o=bpy.context.object; o.data.materials.append(moltenmat('core',.7/k_,1.6,.95))


def scene():
    moon((1.1,0,1.2),4.9,(-.62,-.45,-.66))
    sun('#ffe6c8',4.2,(-.7,.7,-.35)); light(-2.5,-6,-3,'#ff7a20',420,1)
    m=moltenmat('m',1.6,1.5,.35)
    for p,r,L in(((-5.0,-2,-5.2),.85,3.4),((-1.6,-2,-6.1),.5,2.6),((-6.2,-2,-1.6),.45,2.2)): chunk(p,r,m,int(r*10)); trail(p,Vector((1.1,0,1.2))-Vector(p),L,r)
    cam((0,-40,0),(0,0,0),22)


def sky(colour):
    """The evening light. The picture itself stays clear."""
    w = bpy.data.worlds.new("sky")
    sc.world = w
    w.use_nodes = True
    w.node_tree.nodes["Background"].inputs[0].default_value = lin(colour)


sky("#6a2838")
scene()
sc.render.resolution_x = sc.render.resolution_y = int(sys.argv[1]) if len(sys.argv) > 1 else 1024
sc.render.film_transparent = True
sc.render.image_settings.file_format = "PNG"
sc.render.image_settings.color_mode = "RGBA"
sc.render.engine = "CYCLES"
sc.cycles.samples = 64
sc.cycles.use_denoising = True
sc.cycles.max_bounces = 5
sc.cycles.transparent_max_bounces = 32
sc.cycles.sample_clamp_indirect = 4
sc.view_settings.view_transform = "Standard"
sc.render.filepath = str(OUT)
bpy.ops.render.render(write_still=True)
