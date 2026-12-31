"""Compare block decoding checksums to an independent Python PCM16 oracle, no playback."""
import json
import re
import struct
import subprocess
import sys
import wave
from pathlib import Path
exe,out=(Path(p).resolve() for p in sys.argv[1:3])
out.mkdir(exist_ok=False)
rows=[]
for value in sys.argv[3:]:
    path=Path(value).resolve()
    with wave.open(str(path),"rb") as w:
        assert w.getsampwidth()==2 and w.getnchannels() in (1,2)
        channels,rate,frames=w.getnchannels(),w.getframerate(),w.getnframes()
        checksum=0xcbf29ce484222325
        while data:=w.readframes(4096):
            for frame in struct.iter_unpack("<"+"h"*channels,data):
                left=frame[0]/32768
                right=frame[-1]/32768
                for b in struct.pack("<ff",left,right):
                    checksum=((checksum^b)*0x100000001b3)&0xffffffffffffffff
    for block in (257,4096):
        proc=subprocess.run([str(exe),str(path),str(block)],capture_output=True,text=True,encoding="utf8",errors="replace",timeout=20,check=True)
        fields=dict(re.findall(r"(\w+)=(\w+)",proc.stdout))
        assert int(fields["frames"])==frames and int(fields["rate"])==rate and int(fields["channels"])==channels and fields["checksum"]==f"{checksum:016x}"
        assert int(fields["buffers_bytes"])==block*(channels*2+8)
        assert int(fields["decoded_payload_bytes"])==frames*8
        row={"name":path.name,"source_bytes":path.stat().st_size,**fields}
        rows.append(row);print(json.dumps(row),flush=True)
(out/"summary.json").write_text(json.dumps(rows,indent=2))
