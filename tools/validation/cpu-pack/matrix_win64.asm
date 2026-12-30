; N03 experimental 4x4 column-major product. Win64, pointers and count,
; volatile registers only, separate multiply/add (no FMA rounding changes).
bits 64
%macro COLUMN 1
    vbroadcastss xmm4,[rdx+%1]
    vmulps xmm4,xmm0,xmm4
    vbroadcastss xmm5,[rdx+%1+4]
    vmulps xmm5,xmm1,xmm5
    vaddps xmm4,xmm4,xmm5
    vbroadcastss xmm5,[rdx+%1+8]
    vmulps xmm5,xmm2,xmm5
    vaddps xmm4,xmm4,xmm5
    vbroadcastss xmm5,[rdx+%1+12]
    vmulps xmm5,xmm3,xmm5
    vaddps xmm4,xmm4,xmm5
    vmovups [r8+%1],xmm4
%endmacro
section .text align=16
global plusd_mat4_win64
plusd_mat4_win64:
    test r9,r9
    jz .done
.loop:
    vmovups xmm0,[rcx]
    vmovups xmm1,[rcx+16]
    vmovups xmm2,[rcx+32]
    vmovups xmm3,[rcx+48]
    COLUMN 0
    COLUMN 16
    COLUMN 32
    COLUMN 48
    add rcx,64
    add rdx,64
    add r8,64
    dec r9
    jnz .loop
.done:
    vzeroupper
    ret