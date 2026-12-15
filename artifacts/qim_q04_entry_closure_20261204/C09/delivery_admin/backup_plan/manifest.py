#!/usr/bin/env python3
"""PLAN SCRIPT: independent type/hash/mode/link-target manifests. No archive creation."""
import argparse, hashlib, json, os, stat
from pathlib import Path

def require(ok, message):
    if not ok: raise RuntimeError(message)

def sha(path):
    before = path.lstat()
    require(stat.S_ISREG(before.st_mode), 'regular file required: '+str(path))
    h=hashlib.sha256()
    fd=os.open(path,os.O_RDONLY|os.O_NOFOLLOW)
    with os.fdopen(fd,'rb') as f:
        opened=os.fstat(f.fileno())
        require((opened.st_dev,opened.st_ino,opened.st_size,opened.st_mtime_ns,opened.st_ctime_ns)==
                (before.st_dev,before.st_ino,before.st_size,before.st_mtime_ns,before.st_ctime_ns),'file changed before open: '+str(path))
        for b in iter(lambda:f.read(4*1024*1024),b''): h.update(b)
        finished=os.fstat(f.fileno())
        require((finished.st_dev,finished.st_ino,finished.st_size,finished.st_mtime_ns,finished.st_ctime_ns)==
                (opened.st_dev,opened.st_ino,opened.st_size,opened.st_mtime_ns,opened.st_ctime_ns),'opened file changed while hashing: '+str(path))
    after=path.lstat()
    require((before.st_dev,before.st_ino,before.st_size,before.st_mtime_ns,before.st_ctime_ns)==
            (after.st_dev,after.st_ino,after.st_size,after.st_mtime_ns,after.st_ctime_ns),'file changed during read: '+str(path))
    return h.hexdigest()

def scan(base, names):
    require(names and len(names)==len(set(names)), 'unique nonempty roots')
    rows=[]
    for name in sorted(names):
        require(name not in ['', '.', '..'] and Path(name).name==name,'single-component root required')
        root=base/name
        require(root.is_dir() and not root.is_symlink(),'root must be a real directory: '+str(root))
        def visit(p):
            s=p.lstat(); row={'path':p.relative_to(base).as_posix(),'mode':stat.S_IMODE(s.st_mode)}
            if stat.S_ISDIR(s.st_mode):
                row['kind']='directory';rows.append(row)
                for child in sorted(p.iterdir(),key=lambda x:x.name):visit(child)
            elif stat.S_ISREG(s.st_mode):
                row.update(kind='file',size=s.st_size,sha256=sha(p));rows.append(row)
            elif stat.S_ISLNK(s.st_mode):
                # Preserve original target bytes; never dereference during verification.
                row.update(kind='symlink',target=os.readlink(p),size=s.st_size);rows.append(row)
            else:raise RuntimeError('special file is not accepted: '+str(p))
        visit(root)
    return rows

def manifest(base,names):
    rows=scan(base,names)
    return {'schema':'q04-exact-raw-layout-v1','roots':sorted(names),
      'identity':'path type, regular bytes/size/mode, symlink target/size/mode; no symlink dereference',
      'excluded_identity':['timestamps','uid/gid','ACLs','xattrs','allocation/inode/hardlink topology'],
      'entries':rows,'files':sum(x['kind']=='file' for x in rows),'logical_bytes':sum(x.get('size',0) for x in rows if x['kind']=='file')}

def write_new(p,v):
    with p.open('x') as f:json.dump(v,f,indent=2);f.write('\n');f.flush();os.fsync(f.fileno())

def main():
    p=argparse.ArgumentParser(description=__doc__);s=p.add_subparsers(dest='op',required=True)
    a=s.add_parser('capture');a.add_argument('base',type=Path);a.add_argument('out',type=Path);a.add_argument('roots',nargs='+')
    a=s.add_parser('verify');a.add_argument('base',type=Path);a.add_argument('expected',type=Path)
    a=p.parse_args()
    if a.op=='capture':write_new(a.out,manifest(a.base,a.roots))
    else:
        expected=json.loads(a.expected.read_text());actual=manifest(a.base,expected['roots'])
        require(actual==expected,'full path/type/hash/size/mode/symlink identity mismatch')
        print(json.dumps({'status':'EXACT_RAW_LAYOUT_VERIFIED','manifest_sha256':sha(a.expected),'base':str(a.base),'files':actual['files'],'logical_bytes':actual['logical_bytes']}))
if __name__=='__main__':main()
