// World +XZ wind. The integral drives advection; its derivative drives gusts.
vec2 winterWindAxis() { return vec2(0.88,0.48); }
float winterWindTravel(float seconds) {
    return 1.53*seconds+0.64*(1.0-cos(seconds*0.78))+0.19*(1.0-cos(seconds*2.1));
}
float winterWindSpeed(float seconds) {
    return 1.53+0.4992*sin(seconds*0.78)+0.399*sin(seconds*2.1);
}
float winterWindGust(float seconds) {
    return clamp(0.53+0.28*sin(seconds*0.78)+0.19*sin(seconds*2.1),0.0,1.0);
}
