"""Transport only the public v3 APK signing block, keeping key material offline."""
import sys,struct,hashlib,base64,json
from pathlib import Path
from zipfile import ZipFile

def digest(d):
    return hashlib.sha256(d).hexdigest()

def directory(apk):
    eocd = apk.rfind(b'PK\x05\x06',-65557)
    assert eocd > 0 and eocd + 22 == len(apk)
    cd = struct.unpack_from('<I',apk,eocd+16)[0]
    assert apk[cd:cd+4] == b'PK\x01\x02'
    return cd

def unsigned_payload(data):
    d=directory(data)
    assert data[d-16:d]==b'APK Sig Block 42'
    start=d-8-struct.unpack_from('<Q',data,d-24)[0]
    assert 0 < start < d and struct.unpack_from('<Q',data,start)[0] == d-start-8
    return data[:start] + data[d:-6] + struct.pack('<I',start) + data[-2:]

def split(unsigned,signed):
    d=directory(unsigned)
    s=directory(signed)
    assert d<=s and signed[s-16:s]==b'APK Sig Block 42'
    block=signed[d:s]
    assert len(block)<65536
    data=dict(raw=digest(unsigned),apk=digest(signed),block=base64.b64encode(block).decode())
    assert combine(unsigned,data)==signed
    return data

def combine(raw,data):
    assert digest(raw)==data['raw']
    d=directory(raw)
    b=base64.b64decode(data['block'],validate=True)
    signed = raw[:d] + b + raw[d:-6] + struct.pack('<I',d+len(b)) + raw[-2:]
    assert digest(signed)==data['apk']
    return signed

if __name__=='__main__':
    op,raw,apk,signature=sys.argv[1:]
    raw=unsigned_payload(Path(raw).read_bytes())
    if op=='export':
        data=split(raw,Path(apk).read_bytes())
        Path(signature).write_text(json.dumps(data))
    elif op=='apply':
        Path(apk).write_bytes(combine(raw,json.loads(Path(signature).read_text())))
    else:
        raise ValueError(op)
