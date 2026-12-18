// Evaluate the same room volume for material lighting and full-screen composition.
float refugeInterior(vec3 p) {
    if(dot(probeData.refugeDoor.zw,probeData.refugeDoor.zw)<0.5) return 0.0;
    vec3 q=p-probeData.refugeOriginLamp.xyz;
    return (1.0-smoothstep(2.41,2.56,abs(q.z)))
          *(1.0-smoothstep(3.76,4.0,abs(q.x)))
          *smoothstep(0.29,0.49,q.y)*(1.0-smoothstep(3.27,3.40,q.y));
}
