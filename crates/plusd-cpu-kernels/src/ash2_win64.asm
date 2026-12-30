; ASH2 little-endian 48B input -> 36B vertex and 12B UV.
; rcx bytes, rdx vertex output, r8 UV output, r9 row count.
; eax=1 complete, eax=0 nonfinite (discard outputs). No overread.
bits 64
section .rdata align=4
exp_mask: dd 0x7f800000
section .text align=16
global plusd_ash2_decode_win64
plusd_ash2_decode_win64:
    test r9,r9
    jz .ok
    vpbroadcastd ymm2,[rel exp_mask]
.loop:
    vmovups ymm0,[rcx]
    vmovups xmm1,[rcx+32]
    vpand ymm3,ymm0,ymm2
    vpcmpeqd ymm3,ymm3,ymm2
    vpmovmskb eax,ymm3
    test eax,eax
    jnz .bad
    vpand xmm3,xmm1,xmm2
    vpcmpeqd xmm3,xmm3,xmm2
    vpmovmskb eax,xmm3
    test eax,eax
    jnz .bad
    vmovups [rdx],ymm0
    mov eax,[rcx+32]
    mov [rdx+32],eax
    mov r10,[rcx+36]
    mov r11d,[rcx+44]
    mov [r8],r10
    mov [r8+8],r11d
    add rcx,48
    add rdx,36
    add r8,12
    dec r9
    jnz .loop
.ok:
    mov eax,1
    vzeroupper
    ret
.bad:
    xor eax,eax
    vzeroupper
    ret