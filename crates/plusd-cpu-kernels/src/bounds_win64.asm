; Static indexed AABB reduction. Win64: RCX vertices[40B], RDX indices,
; R8 count >0, R9 Bounds3 (lo[3], hi[3]). Checked finite xyz and valid indices.
bits 64
section .rdata align=4
posinf: dd 0x7f800000
neginf: dd 0xff800000
section .text align=16
global plusd_bounds_win64
plusd_bounds_win64:
    vbroadcastss xmm1,[rel posinf]
    vbroadcastss xmm2,[rel neginf]
.loop:
    mov eax,[rdx]
    imul r10,rax,40
    vmovq xmm0,[rcx+r10]
    vpinsrd xmm0,xmm0,dword [rcx+r10+8],2
    vminps xmm1,xmm1,xmm0
    vmaxps xmm2,xmm2,xmm0
    add rdx,4
    dec r8
    jnz .loop
    vmovq [r9],xmm1
    vpextrd [r9+8],xmm1,2
    vmovq [r9+12],xmm2
    vpextrd [r9+20],xmm2,2
    vzeroupper
    ret