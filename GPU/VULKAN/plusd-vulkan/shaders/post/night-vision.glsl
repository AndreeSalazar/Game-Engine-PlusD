// Neuronal Web: local display curve after exposure/tone map, before route UI.
// No depth, neighbor, history, material or light queries: only visible RGB.
vec3 neuronalNightVision(vec3 color,float strength) {
    vec3 luma=vec3(0.2126,0.7152,0.0722);
    float y=dot(color,luma);
    float peak=max(color.r,max(color.g,color.b));
    if(y<=0.00001 || strength<=0.0) return color;
    float dark=(1.0-smoothstep(0.0,0.48,y))*(1.0-smoothstep(0.60,1.0,peak));
    float weight=dark*clamp(strength,0.0,1.0);
    if(weight<=0.0) return color;
    float lifted=y+0.16*(y/(y+0.018))*weight;
    vec3 adjusted=color*(lifted/y);
    adjusted=mix(adjusted,vec3(lifted),0.10*weight);
    adjusted*=mix(vec3(1.0),vec3(0.92,1.0,1.10),0.45*weight);
    float adjustedPeak=max(adjusted.r,max(adjusted.g,adjusted.b));
    return max(adjusted*min(1.0,max(1.0,peak)/max(adjustedPeak,0.00001)),vec3(0.0));
}
