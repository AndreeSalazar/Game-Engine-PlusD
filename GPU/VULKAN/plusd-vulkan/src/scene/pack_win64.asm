; Windows x64 ABI, AVX2 candidate for PlusD vertex packing.
; rcx: 10-f32 source, rdx: optional 3-f32 UV, r8: 17-f32 output, r9: count.
; All touched registers volatile. No over-read, no over-write, unaligned safe.
bits 64
section .text align=16
global plusd_pack_win64
plusd_pack_win64:
    test r9,r9
    jz .done
    vpxor xmm2,xmm2,xmm2
    test rdx,rdx
    jz .default_uv
.uv_loop:
    vmovups ymm0,[rcx]
    vmovq xmm1,[rcx+32]
    vmovups [r8],ymm0
    vmovq [r8+32],xmm1
    vmovups [r8+40],xmm2
    mov r10,[rdx]
    mov r11d,[rdx+8]
    mov [r8+56],r10
    mov [r8+64],r11d
    add rcx,40
    add rdx,12
    add r8,68
    dec r9
    jnz .uv_loop
    jmp .done
.default_uv:
    mov r10,0xbf800000bf800000
.default_loop:
    vmovups ymm0,[rcx]
    vmovq xmm1,[rcx+32]
    vmovups [r8],ymm0
    vmovq [r8+32],xmm1
    vmovups [r8+40],xmm2
    mov [r8+56],r10
    mov dword [r8+64],0
    add rcx,40
    add r8,68
    dec r9
    jnz .default_loop
.done:
    vzeroupper
    ret