; N04 experimental Win64 AVX four side planes. Volatile registers only.
; rcx: normals[3][4], rdx: abs normals[3][4], r8: center[3], r9: half[3].
; result 0 outside, 1 partial, 2 inside. No allocation, FMA or state mutation.
bits 64
section .text
global plusd_frustum_sides_win64
plusd_frustum_sides_win64:
    vbroadcastsd ymm0, [r8]
    vmulpd ymm0, ymm0, [rcx]
    vbroadcastsd ymm1, [r8+8]
    vmulpd ymm1, ymm1, [rcx+32]
    vaddpd ymm0, ymm0, ymm1
    vbroadcastsd ymm1, [r8+16]
    vmulpd ymm1, ymm1, [rcx+64]
    vaddpd ymm0, ymm0, ymm1
    vbroadcastsd ymm2, [r9]
    vmulpd ymm2, ymm2, [rdx]
    vbroadcastsd ymm3, [r9+8]
    vmulpd ymm3, ymm3, [rdx+32]
    vaddpd ymm2, ymm2, ymm3
    vbroadcastsd ymm3, [r9+16]
    vmulpd ymm3, ymm3, [rdx+64]
    vaddpd ymm2, ymm2, ymm3
    vxorpd ymm4, ymm4, ymm4
    vaddpd ymm3, ymm0, ymm2
    vcmppd ymm3, ymm3, ymm4, 17
    vmovmskpd eax, ymm3
    test eax, eax
    jnz .outside
    vsubpd ymm3, ymm0, ymm2
    vcmppd ymm3, ymm3, ymm4, 29
    vmovmskpd eax, ymm3
    cmp eax, 15
    sete al
    movzx eax, al
    inc eax
    vzeroupper
    ret
.outside:
    xor eax, eax
    vzeroupper
    ret
