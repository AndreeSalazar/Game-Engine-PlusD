// Nieves radio desk, room-local metres. One bounded diffuse bounce from the
// lit tabletop and a weaker one from the pale backing. No screen history.
vec3 refugeStudioBounce(vec3 q,vec3 n,vec3 albedo){
    vec3 d=q-vec3(2.24,1.40,-1.14);
    float d2=dot(d,d);
    if(d2>4.0) return vec3(0);
    // Down-facing surfaces and the radio front can see the lit wood; the
    // tabletop cannot illuminate itself. Fade immediately below its thickness.
    vec3 l=vec3(-0.26,0.08,-0.49)-d;
    float front=max(0.0,dot(n,l*inversesqrt(max(dot(l,l),0.04))));
    float up=smoothstep(-0.055,0.065,d.y);
    float under=(1.0-smoothstep(-0.44,0.045,d.y))*max(0.0,-n.y);
    float edge=1.0-smoothstep(1.0,3.8,d2);
    vec3 woodBounce=refugeStudioColor*vec3(0.92,0.66,0.45);
    vec3 backing=refugeStudioColor*(max(0.0,n.z)*0.21);
    return albedo*(woodBounce*(0.83*front*up+0.22*under)+backing)
           *edge/(0.74+1.6*d2);
}

float contactPatch(vec2 xz,vec2 center,vec2 halfWidth,float spread){
    vec2 d=max(abs(xz-center)-halfWidth,vec2(0));
    return 1.0-smoothstep(0.0,spread,length(d));
}

float refugeStudioContact(vec3 q,vec3 n){
    if(n.y<0.75 || q.x<1.40 || q.x>3.12 || q.z< -1.73 || q.z> -0.68) return 0.0;
    float contact=0.0;
    if(abs(q.y-1.403)<0.033){
        contact=max(contact,contactPatch(q.xz,vec2(1.67,-1.407),vec2(0.164,0.092),0.087)*0.41);
        contact=max(contact,contactPatch(q.xz,vec2(2.88,-1.01),vec2(0.040),0.069)*0.39);
        contact=max(contact,contactPatch(q.xz,vec2(2.52,-1.25),vec2(0.12,0.10),0.075)*0.30);
    }else if(abs(q.y-0.50)<0.055){
        vec2 leg=vec2(q.x<2.27?1.63:2.91,q.z> -1.19? -0.93: -1.45);
        contact=contactPatch(q.xz,leg,vec2(0.053),0.10)*0.48;
    }
    return contact*smoothstep(0.75,0.97,n.y);
}
