#include "scene-probe-data.glsl"
#include "../shadow/local-spot.glsl"

bool probeVisible(vec3 origin, vec3 receiver) {
    vec3 delta=receiver-origin;
    vec3 signs=mix(vec3(-1.0),vec3(1.0),greaterThanEqual(delta,vec3(0.0)));
    vec3 inverse=signs/max(abs(delta),vec3(0.00001));
    for (int i=0; i<int(probeData.header.y); ++i) {
        ProbeBlocker blocker=probeData.blockers[i];
        vec3 a=(blocker.lower.xyz-origin)*inverse;
        vec3 b=(blocker.upper.xyz-origin)*inverse;
        vec3 t0=min(a,b);
        vec3 t1=max(a,b);
        float enter=max(max(t0.x,t0.y),t0.z);
        float exit=min(min(t1.x,t1.y),t1.z);
        if (min(exit,0.998)>max(enter,0.002)) return false;
    }
    return true;
}

// World-space immutable dependency list: bits denote blockers whose
// bounds can meet the source sphere (including receiver offset).
// The same slab test/order is kept; only impossible blockers vanish.
bool probeVisibleRegion(vec3 origin, vec3 receiver, float encoded) {
    if (encoded<1.0 || encoded>65536.0 || any(isnan(receiver)) || any(isinf(receiver)))
        return probeVisible(origin,receiver);
    uint mask=uint(encoded)-1u;
    if(mask==0u) return true;
    vec3 delta=receiver-origin;
    vec3 signs=mix(vec3(-1.0),vec3(1.0),greaterThanEqual(delta,vec3(0.0)));
    vec3 inverse=signs/max(abs(delta),vec3(0.00001));
    while(mask!=0u){
        int i=findLSB(mask);
        mask &= mask-1u;
        if(i>=int(probeData.header.y)) return probeVisible(origin,receiver);
        ProbeBlocker blocker=probeData.blockers[i];
        vec3 a=(blocker.lower.xyz-origin)*inverse;
        vec3 b=(blocker.upper.xyz-origin)*inverse;
        vec3 t0=min(a,b);
        vec3 t1=max(a,b);
        float enter=max(max(t0.x,t0.y),t0.z);
        float exit=min(min(t1.x,t1.y),t1.z);
        if (min(exit,0.998)>max(enter,0.002)) return false;
    }
    return true;
}

// A packed immutable 5x5 world XZ grid in reserved blocker.w lanes.
// Only candidate identities are persisted; light, normals and visibility
// remain current. Old or invalid metadata selects the original full mask.
float probeGridWord(int index) {
    ProbeBlocker record=probeData.blockers[index/2];
    return index%2==0?record.lower.w:record.upper.w;
}
uint worldProbeCandidates(vec3 point) {
    int count=clamp(int(probeData.header.x),0,16);
    uint allProbes=(1u<<uint(count))-1u;
    if(probeGridWord(0)!=12371.0 || any(isnan(point)) || any(isinf(point))
        || any(greaterThan(abs(point.xz),vec2(4096.0)))) return 0xffffffffu;
    vec2 origin=vec2(probeGridWord(1),probeGridWord(2));
    float side=probeGridWord(3);
    if(!(side>=1.0 && side<=2048.0) || any(isnan(origin)) || any(isinf(origin))) return 0xffffffffu;
    vec2 cell=(point.xz-origin)/side;
    if(any(lessThan(cell,vec2(0.0))) || any(greaterThanEqual(cell,vec2(5.0)))) return 0xffffffffu;
    ivec2 ij=ivec2(floor(cell));
    float encoded=probeGridWord(4+ij.x+5*ij.y);
    if(!(encoded>=0.0 && encoded<=65535.0) || floor(encoded)!=encoded) return 0xffffffffu;
    uint result=uint(encoded);
    if((result & ~allProbes)!=0u) return 0xffffffffu;
    return result;
}
void accumulateIrradiance(int i,vec3 point,vec3 normal,inout vec3 sum,inout float total) {
    IrradianceProbe probe=probeData.probes[i];
    vec3 delta=point-probe.positionRadius.xyz;
    float radius=probe.positionRadius.w;
    float radial=1.0-dot(delta,delta)/(radius*radius);
    if(radial<=0.0) return;
    float weight=radial*radial;
    if(!probeVisibleRegion(probe.positionRadius.xyz,point+normal*0.035,probe.color.w)) return;
    // Occluded probes must not dilute the blend of visible probes.
    total+=weight;
    float angle=dot(normal,probe.directionStrength.xyz);
    float hemisphere=0.08+0.92*max(angle,0.0);
    sum+=probe.color.rgb*(weight*hemisphere*probe.directionStrength.w);
}
vec3 sampleIrradiance(vec3 point, vec3 normal, vec3 ambient) {
    if (probeData.header.x<0.5) return vec3(0.0);
    vec3 sum=vec3(0.0);
    float total=0.0;
    uint candidates=worldProbeCandidates(point);
    if(candidates==0xffffffffu){
        for(int i=0;i<int(probeData.header.x);++i)
            accumulateIrradiance(i,point,normal,sum,total);
    }else{
        while(candidates!=0u){
            int i=findLSB(candidates);
            candidates &= candidates-1u;
            accumulateIrradiance(i,point,normal,sum,total);
        }
    }
    // Recover a bounded receiving surface response from its ambient RGB.
    vec3 response=clamp(ambient/max(skyLight()*0.43,vec3(0.065)),0.0,0.90);
    vec3 sky=skyLight();
    vec3 sun=keyLight();
    vec3 illumination=0.45*sky+0.55*sun;
    return response*illumination*sum/max(1.0,total);
}

#include "refuge-room.glsl"
#include "refuge-lamp.glsl"
#include "refuge-studio.glsl"
#include "refuge-studio-detail.glsl"
#include "practical-shape.glsl"

// Separate, bounded descriptor range for optional finite area emitters.
struct LocalAreaShape { vec4 normalHalfWidth; vec4 rightHalfHeight; };
layout(set=0,binding=11,std140) uniform LocalAreaData { LocalAreaShape shape[8]; } localArea;
#include "clustered-local.glsl"

// Isotropic practical lights use a finite-radius quadratic window and inverse-square
// falloff. Their radiance is stored with the indirect channel so sun shadows do not
// incorrectly suppress light from a lamp on the opposite side of an occluder.
vec3 sampleLocalLightsMaterial(vec3 point, vec3 normal, vec3 view, vec3 albedo,
                               float roughness, bool twoSided, float specWeight, vec3 f0,
                               bool energyBalanced) {
    vec3 sum = vec3(0.0);
    // Only the world PBR path opts in. Artistic/refugio lighting remains
    // byte-for-byte the same formula in the false specialization.
    vec3 viewTransmission=energyBalanced?materialTransmission(dot(normal,view),f0):vec3(1.0);
    float nightPools=mod(probeData.winterMoonClock.w,4.0)>=2.0?smoothstep(0.24,0.94,probeData.winterNight.x):0.0;
    bool roomActive=dot(probeData.refugeDoor.zw,probeData.refugeDoor.zw)>0.5;
    vec3 q=point-probeData.refugeOriginLamp.xyz;
    bool shaped=nievesPracticals();
    float stormArt=nievesStormArt();
    // A warm pool on the landing. Preserve the authored fixture positions and occluders.
    float landing=roomActive && nightPools>0.0
        ?smoothstep(2.50,2.96,q.z)*(1.0-smoothstep(4.8,7.15,q.z))
           *(1.0-smoothstep(2.1,3.85,abs(q.x-1.1)))*(1.0-smoothstep(0.64,1.53,q.y))
        :0.0;
    int cell=clusterCell(point);
    bool clustered=cell>=0;
    int word=-1; uint bits=0u;
    // Exactly one of the two emitter banks. Same finite-area/point shading below.
    for (int visit=0; visit<(clustered?256:8); ++visit) {
        int i=clustered?clusterNext(cell,word,bits):visit;
        if(i<0 || (!clustered && i>=int(probeData.header.z))) break;
        ScenePointLight light;
        LocalAreaShape area;
        if(clustered) {
            light=ScenePointLight(clusterVector(i,0),clusterVector(i,1));
            area=LocalAreaShape(clusterVector(i,2),clusterVector(i,3));
        }else {
            light=probeData.pointLights[i]; area=localArea.shape[i];
        }
        vec3 sourcePosition=light.positionRadius.xyz;
        bool finiteArea = abs(area.normalHalfWidth.w) > 0.0;
        float areaVariance = 0.0;
        if(finiteArea) {
            vec3 toReceiver = point-sourcePosition;
            vec3 right = area.rightHalfHeight.xyz;
            vec3 up = cross(area.normalHalfWidth.xyz,right);
            vec2 extent=vec2(abs(area.normalHalfWidth.w),area.rightHalfHeight.w);
            vec2 local=vec2(dot(toReceiver,right),dot(toReceiver,up));
            bool ellipse=area.normalHalfWidth.w<0.0;
            local=ellipse?local/max(1.0,length(local/extent)):clamp(local,-extent,extent);
            sourcePosition += right*local.x+up*local.y;
            areaVariance=dot(extent,extent)/(ellipse?4.0:3.0);
        }
        vec3 offset = sourcePosition - point;
        float distanceSquared = dot(offset, offset);
        float radiusSquared = light.positionRadius.w * light.positionRadius.w;
        if (distanceSquared >= radiusSquared || distanceSquared < 0.04) continue;

        vec3 direction = offset * inversesqrt(distanceSquared);
        float emitterFacing=finiteArea?max(dot(area.normalHalfWidth.xyz,-direction),0.0):1.0;
        if(emitterFacing<=0.0) continue;
        vec3 shadingNormal = normal;
        float facing = dot(normal, direction);
        if (twoSided && facing < 0.0) shadingNormal = -normal;
        float ndl = twoSided ? abs(facing) : max(facing, 0.0);
        if (ndl <= 0.0) continue;
        // The selected spotlight uses actual geometry where its projection is
        // valid. Other emitters and out-of-frustum receivers keep the proxy.
        float proxy=(probeData.header.w>0.5 &&
            !probeVisible(light.positionRadius.xyz,point+shadingNormal*0.045))?0.0:1.0;
        float visibility=clustered?proxy:spotVisibility(i,point,shadingNormal,proxy);
        if(visibility<=0.0) continue;
        float edge = 1.0 - distanceSquared / radiusSquared;
        float irradiance = light.colorLumens.w * edge * edge
                         / (12.566371 * max(distanceSquared + areaVariance, 0.25));
        // One-sided Lambertian output. Total flux normalized as a hemispherical source.
        if(finiteArea) irradiance *= 4.0*emitterFacing;
        vec3 emitter=light.positionRadius.xyz-probeData.refugeOriginLamp.xyz;
        bool porch=roomActive && abs(emitter.x-0.96)<0.25&&emitter.z>2.8&&emitter.z<4.0;
        if(landing>0.0 && porch) irradiance*=1.0+1.95*nightPools*landing;
        if(shaped){
            float directed=practicalCone(direction,normalize(vec3(0,1,-0.28)),0.03,0.86);
            float cutoff=porch?mix(0.19,0.98,directed):mix(0.58,1.0,directed);
            // A dimmer floor fill, with the real wall and the lampshade doing the shaping.
            bool fill=porch && emitter.y<1.55;
            irradiance*=cutoff*(fill?0.55:1.0);
            if(porch && !fill){
                float splash=(1.0-smoothstep(2.0,3.25,abs(q.x-0.96)))
                            *smoothstep(2.58,2.96,q.z)*(1.0-smoothstep(5.3,7.1,q.z));
                irradiance*=1.0+(0.29+0.55*stormArt*directed)*splash*max(shadingNormal.y,0.0);
                // Protect the eaves from the more forceful downward accent.
                irradiance*=mix(1.0,mix(0.59,1.04,directed),0.68*stormArt);
            }
        }
        float effectiveRoughness=finiteArea?sqrt(clamp(roughness*roughness+areaVariance/max(distanceSquared+areaVariance,0.25),0.002025,1.0)):roughness;
        vec3 specular = clamp(materialSpec(shadingNormal, view, direction, effectiveRoughness, f0), vec3(0.0), vec3(1.5));
        vec3 chroma=porch?light.colorLumens.rgb*mix(vec3(1),vec3(1.14,0.96,0.78),stormArt):light.colorLumens.rgb;
        vec3 diffuse=energyBalanced
            ?albedo*viewTransmission*materialTransmission(ndl,f0):albedo;
        sum += (diffuse * 0.318309886 + specular * specWeight)
             * chroma * (irradiance * ndl * visibility);
    }
    // This practical is confined to its room; the exterior proxy keeps its existing blockers.
    float indoors=refugeInterior(point);
    // Evaluate the volume a few centimetres inside the actual inward wall
    // face. The outward siding keeps its original lighting, with no light patch
    // bounded to a rectangle at the wall and tabletop joint.
    if(roomActive && abs(q.x)>3.76 && abs(q.x)<3.88 && sign(q.x)*normal.x< -0.65)
        indoors=max(indoors,refugeInterior(point-vec3(0.112*sign(q.x),0,0)));
    // Small teal pools on the snow: skip this loop when the network is off or indoors.
    if(probeData.serviceLights[0].x>1.5 && indoors<0.02){
        for(int i=0;i<int(probeData.serviceLights[0].z);++i){
            vec4 bulb=probeData.serviceLights[i+1];
            vec3 delta=bulb.xyz-point;
            float d2=dot(delta,delta);
            if(d2>bulb.w*bulb.w || d2<0.025) continue;
            float edge=1.0-d2/(bulb.w*bulb.w);
            float invD=inversesqrt(d2);
            float lambert=max(0.0,dot(normal,delta*invD));
            // The hood directs the extra light towards the snow, not into the sky.
            float under=shaped?practicalCone(delta*invD,vec3(0,1,0),0.19,0.80):smoothstep(-0.08,0.56,delta.y*invD);
            vec3 poolColor=vec3(0.15,0.80,0.62)+nightPools*vec3(0.18,0.20,0.21);
            if(shaped){
                // Approximate a finite diffuser. The shoulder stops a drift
                // close to the bulb from turning into a solid cyan patch.
                float reach=edge*edge;
                float current=(mix(0.18,0.43,under)+1.62*nightPools*under*(1.0-0.66*landing)
                    *(mod(probeData.winterMoonClock.w,8.0)>=4.0?0.24:1.0))/(0.72+d2);
                current=current/(1.0+0.9*current);
                float nearPost=1.0-smoothstep(0.06,0.24,length(delta.xz));
                float foot=smoothstep(0.56,0.91,delta.y);
                float contact=1.0-0.59*nearPost*foot;
                // Keep the lens teal but let the snow retain its own color and detail.
                vec3 spill=mix(poolColor,vec3(0.62,0.88,0.89),0.39);
                sum+=albedo*spill*(current*reach*lambert*contact);
            }else{
                sum+=albedo*poolColor*((0.44+2.15*nightPools*under*(1.0-0.66*landing)
                    *(mod(probeData.winterMoonClock.w,8.0)>=4.0?0.24:1.0))*edge*edge*lambert/(0.48+d2));
            }
        }
    }
    bool focus=roomActive && refugeStudioReady() && refugeStudioFocus();
    if(indoors>0.02 && refugeStudioReady()){
        float beam=focus?refugeStudioBeam(q):1.0;
        if(refugeStudioDetail()){
            float roomFill=focus?mix(0.30,0.87,beam):1.0;
            sum+=refugeStudioBounce(q,normal,albedo)*indoors*roomFill;
        }
        vec3 towards=refugeStudioCenter-q;
        float d2=dot(towards,towards);
        if(towards.y>0.018 && d2<11.5){
            float d=sqrt(d2);
            vec3 l=towards/max(d,0.09);
            float hood=smoothstep(0.12,0.75,l.y);
            if(focus){
                // A low outer lobe retains a readable secondary shadow on the
                // tool case while the task light concentrates on the receiver.
                float task=1.0-smoothstep(0.50,1.33,length((q-vec3(1.86,1.48,-1.18))*vec3(1.0,0.48,1.48)));
                hood*=mix(0.47-0.14*stormArt,0.72,beam)+(0.98+0.57*stormArt)*beam*task;
            }
            float vis=1.0;
            if(q.y<1.40){
                vec3 dir=-l;
                vec3 signs=mix(vec3(-1),vec3(1),greaterThanEqual(dir,vec3(0)));
                LampRay lamp=LampRay(refugeStudioCenter,dir,signs/max(abs(dir),vec3(0.0001)),d-0.01);
                vis=1.0-0.94*lampBox(lamp,vec3(2.27,1.36,-1.19),vec3(0.776,0.044,0.374));
            }
            if(refugeStudioDetail()) {
                vis*=1.0-0.94*refugeCupOcclusion(q);
                vis*=1.0-0.93*refugeCaseOcclusion(q,refugeStudioCenter,vec3(0.61,0.25,0.35));
            }
            float strength=hood*max(0.0,dot(normal,l))*vis*indoors*(1.0-smoothstep(7.0,11.5,d2));
            float gloss=clamp(dielectricSpec(normal,view,l,roughness),0.0,0.88)*specWeight;
            sum+=refugeStudioColor*(albedo*(4.65/(1.05+d2))+vec3(gloss*2.25))*strength;
            // Extend the ceiling emitter analytically on worn horizontal boards.
            // It evaluates an area-light highlight; it does not reflect scene geometry.
            if(shaped && q.y<0.63 && normal.y>0.65){
                float floorFade=1.0-smoothstep(0.53,0.63,q.y);
                float sheen=practicalSoftSheen(q,normal,view,refugeStudioCenter,roughness);
                // Fade the light blocked by the desk instead of stamping its
                // binary silhouette into the floor reflection.
                float softVisibility=mix(0.42,1.0,vis);
                // The fragment also has to fade before the enclosing light
                // radius test. Without this, a smooth lobe is still cut into a disk.
                float rangeFade=1.0-smoothstep(7.15,11.5,d2);
                sum+=refugeStudioColor*(floorFade*softVisibility*sheen*rangeFade*0.145);
            }else if(!shaped && q.y<0.60 && normal.y>0.75 && roughness<0.70){
                vec3 mirror=reflect(-view,normal);
                if(mirror.y>0.19){
                    vec2 emitter=q.xz+mirror.xz*(towards.y/mirror.y);
                    vec2 uv=abs(emitter-refugeStudioCenter.xz)/vec2(0.63,0.41);
                    float shine=1.0-smoothstep(0.36,2.45,max(uv.x,uv.y));
                    float sheen=shine*vis*(1.0-smoothstep(0.27,0.68,roughness));
                    sum+=refugeStudioColor*smoothstep(0.55,0.93,normal.y)*((focus?0.13:0.20)*sheen);
                }
            }
        }
    }
    float gain=indoors*probeData.refugeOriginLamp.w*(refugeStudioReady()?0.64:1.0);
    if(gain>0.0001) {
        vec3 local=point-probeData.refugeOriginLamp.xyz;
        vec3 toLamp=refugeLampCenter-local;
        float distanceToLamp=length(toLamp);
        float d2=max(0.06,distanceToLamp*distanceToLamp);
        vec3 direction=toLamp/max(distanceToLamp,0.001);
        float facing=clamp(dot(normal,direction),0.0,1.0);
        float visibility=refugeLampVisibility(local,toLamp,distanceToLamp);
        if(refugeStudioDetail())
            visibility*=1.0-0.91*refugeCaseOcclusion(local,refugeLampCenter,vec3(0.09,0.13,0.085));
        float reach=max(0.0,1.0-d2/32.0);
        // Warm room fill is broad and modest. Only direct light casts a silhouette.
        float f=(focus?0.070:0.12)+0.88*facing*visibility;
        float localWarm=focus?mix(0.62,0.98,1.0-smoothstep(0.62,2.42,d2)):1.0;
        sum+=vec3(1.0,0.61,0.30)*albedo*(gain*f*reach*reach*7.2*localWarm/(0.72+d2));
    }
    // A little warm light returns from the porch through the real aperture.
    // Keep it low enough to locate the exit without competing with the radio.
    if(focus && q.z>1.05 && q.z<2.65 && q.y<0.82 && indoors>0.02){
        float leaf=clamp((1.0-probeData.refugeDoor.z)/0.93,0.0,1.0);
        float along=smoothstep(1.09,2.25,q.z);
        float left=1.68-1.45*leaf;
        float band=smoothstep(left-0.12,left+0.12,q.x)*(1.0-smoothstep(1.57,1.78,q.x));
        sum+=albedo*vec3(1.0,0.58,0.29)*(leaf*along*band*max(normal.y,0.0)*0.37*indoors);
    }
    if(dot(probeData.winterMoonClock.xyz,probeData.winterMoonClock.xyz)>0.5 &&
       roomActive && probeData.refugeOriginLamp.w>0.0001){
        float opening=clamp((1.0-probeData.refugeDoor.z)/0.93,0.0,1.0);
        float reach=8.10+nightPools*0.70;
        if(q.z>2.63 && q.z<reach && abs(q.x-1.0)<3.1 && opening>0.01){
            vec3 src=vec3(0.98,1.78+0.13*nightPools,1.71+0.19*nightPools);
            vec3 delta=q-src;
            vec3 seam=src+delta*((2.64-src.z)/delta.z);
            float left=1.68-1.45*opening;
            float gate=smoothstep(left-0.04,left+0.05,seam.x)
                *(1.0-smoothstep(1.63,1.72,seam.x))
                *smoothstep(0.47,0.58,seam.y)*(1.0-smoothstep(2.47,2.63,seam.y));
            float d2=dot(delta,delta);
            float facing=max(0.0,dot(normal,-delta*inversesqrt(d2)));
            float fall=1.0-smoothstep(2.8,reach,q.z);
            sum+=albedo*vec3(1.0,0.53,0.23)
                *((1.80+4.20*nightPools)*gate*fall*facing*probeData.refugeOriginLamp.w/(0.78+d2));
        }
    }
    return sum;
}

vec3 sampleLocalLightsWithF0(vec3 point, vec3 normal, vec3 view, vec3 albedo,
                               float roughness, bool twoSided, float specWeight, vec3 f0) {
    return sampleLocalLightsMaterial(point,normal,view,albedo,roughness,twoSided,specWeight,f0,false);
}
vec3 sampleLocalLightsEnergy(vec3 point, vec3 normal, vec3 view, vec3 diffuse,
                             float roughness, float specWeight, vec3 f0) {
    return sampleLocalLightsMaterial(point,normal,view,diffuse,roughness,false,specWeight,f0,true);
}
vec3 sampleLocalLightsWithSpec(vec3 point, vec3 normal, vec3 view, vec3 albedo,
                               float roughness, bool twoSided, float specWeight) {
    return sampleLocalLightsWithF0(point,normal,view,albedo,roughness,twoSided,specWeight,vec3(0.04));
}
vec3 sampleLocalLights(vec3 point, vec3 normal, vec3 view, vec3 albedo,
                       float roughness, bool twoSided) {
    return sampleLocalLightsWithSpec(point,normal,view,albedo,roughness,twoSided,1.0);
}
