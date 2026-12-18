// World +XZ wind. Travel and speed are integrated by the weather clock on CPU.
vec2 winterWindAxis() { return vec2(0.88,0.48); }
float winterWindGust(float seconds) {
    return clamp(0.53+0.28*sin(seconds*0.78)+0.19*sin(seconds*2.1),0.0,1.0);
}
