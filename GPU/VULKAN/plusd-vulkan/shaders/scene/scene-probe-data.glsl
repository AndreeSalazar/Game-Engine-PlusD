struct IrradianceProbe {
    vec4 positionRadius;
    vec4 directionStrength;
    vec4 color;
};
struct ProbeBlocker {
    vec4 lower;
    vec4 upper;
};
struct ScenePointLight {
    vec4 positionRadius;
    vec4 colorLumens;
};

// std140 contract shared by the scene's vertex and fragment stages.
#ifndef SCENE_PROBE_BINDING
#define SCENE_PROBE_BINDING 7
#endif
layout(set=0,binding=SCENE_PROBE_BINDING,std140) uniform SceneProbeData {
    vec4 transform;
    vec4 animation;
    vec4 eye; // xyz: previous eye; w: optional normalized action phase + 1, zero disabled
    vec4 header;
    IrradianceProbe probes[16];
    ProbeBlocker blockers[16];
    ScenePointLight pointLights[8];
    vec4 winterOrigins;
    vec4 winterContacts[256];
    uvec4 winterCells[256];
    vec4 winterWeather;
    vec4 winterFootBounds;
    vec4 winterFeet[32];
    vec4 winterContactLook; // x: enhanced snow material / contact pass
    vec4 winterFootFill[4]; // metres deposited in each boot print (same order as winterFeet)
    vec4 fracturePoses[64];
    vec4 eyeTorch;
    vec4 fractureRolls[64];
    vec4 fractureRigid[128]; // pairs: rest pivot/validity, then orientation XYZW
    vec4 winterClouds; // phase/enabled, cover, lower travel, upper travel
    vec4 winterSkyCamera[4]; // eye, right, up, forward in world space; right.w: refuge light; up.w: refuge output; forward.w: door draft
    vec4 winterGroundParams;
    vec4 winterGroundBox;
    vec4 winterGroundHeight[73];
    vec4 refugeOriginLamp; // origin xyz, lantern gain
    vec4 refugeDoor;       // pivot xz, cosine sine (zero for exterior-only scenes)
    vec4 refugeChest;     // pivot yz, cosine sine
    vec4 refugeCup;       // cup slide and shadow toggle, then case slide and shadow toggle
    vec4 refugeWetBounds; // min xz, max xz; empty when all marks are dry
    vec4 refugeWetFeet[16]; // pairs of xz/wet/slush and heading/foot/pressure
    vec4 refugeRoute[2]; // shelter xz, portal xz; chart, map (1), ink (-1-phase) or charge (-3-amount; art -5-amount), meter + 1
    vec4 serviceLights[5]; // state, bloom bypass, count, enabled; then four xyz/radius bulbs
    vec4 winterNight; // night factor, valley floor, storm, advected travel
    vec4 winterMoonClock; // moon direction and flags: fog, pools, color script, material debug
    vec4 shadowCascade[3]; // XY offsets, span, w: world lighting [0], software rays [1]
    vec4 localShadow[2]; // forward/index+1, focal/near/far/directional span (0=800,4096=pilot); source origin in pointLights
} probeData;
