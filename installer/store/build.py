"""Build and re-open a single-architecture MSIX. Never install, sign or upload."""
from pathlib import Path
from xml.sax.saxutils import escape,quoteattr
import hashlib,json,subprocess,tempfile,zipfile,re,os,struct,argparse
import xml.etree.ElementTree as ET

msix=Path(__file__).resolve().parent
app=msix.parents[1]
files={
    'snapling.exe':'target/release/snapling.exe',
    'LICENSE':'LICENSE',
    'Readme.txt':'installer/store/Readme.txt',
    '来源与许可.txt':'portable/来源与许可.txt',
    'snapling-swift.ico':'assets/snapling.ico',
    'RustNotices.txt':'target/redist/RustNotices.txt',
    **{f'kernel/{f}':f'target/pi/{f}' for f in ['node.exe','pi.cjs','lan.cjs','pdf.cjs','PiNotices.txt','models.json']}
}
def require(ok,msg):
    if not ok: raise ValueError(msg)
def digest(content):
    return hashlib.sha256(content).hexdigest()
def manifest(data):
    for name in ['Name','Publisher','PublisherDisplayName','DisplayName','Version']:
        v=data[name]
        require(isinstance(v,str) and v.strip()==v and v.isprintable() and v, name)
    require(re.fullmatch(r'[A-Za-z0-9.-]{3,50}',data['Name']),"Check Identity Name")
    require(data['Publisher'].startswith('CN=') and len(data['Publisher'])<=8192,'Publisher')
    require(re.fullmatch(r'[1-9][0-9]{0,4}\.[0-9]{1,5}\.[0-9]{1,5}\.0',data['Version']) and
            all(int(n)<=65535 for n in data['Version'].split('.')),'Store version')
    values={k:quoteattr(v) for k,v in data.items() if isinstance(v,str)}
    values.update(DisplayText=escape(data['DisplayName']),PublisherText=escape(data['PublisherDisplayName']))
    return (msix/'AppxManifest.template.xml').read_text(encoding='utf8').format(**values).encode()
def run():
    par=argparse.ArgumentParser()
    par.add_argument('--identity',type=Path,default=msix/'identity.example.json')
    par.add_argument('--out', type=Path, required=True)
    opts=par.parse_args()
    output=opts.out.resolve()
    require(output.suffix.lower()=='.msix' and not output.exists(),'Specify a new .msix path')
    output.parent.mkdir(parents=True,exist_ok=True)
    identity=json.loads(opts.identity.read_text(encoding='utf-8-sig'))
    sdk=Path(os.environ['ProgramFiles(x86)'])/'Windows Kits/10/bin'
    make=max(sdk.glob('10.0.*/x64/makeappx.exe'),key=lambda p: tuple(map(int,p.parents[1].name.split('.'))))
    payload={k:app/v for k,v in files.items()}
    for name,size in [('StoreLogo',50),('Square44x44Logo',44),('Square150x150Logo',150)]:
        key=f'Assets/{name}.png'
        src=msix/key
        require(struct.unpack('>II',src.read_bytes()[16:24])==(size,size),key)
        payload[key]=src
    xml=manifest(identity)
    manifest_root=ET.fromstring(xml)
    require(manifest_root.find('.//{*}StartupTask').get('TaskId')=='SnaplingStartup','startup task')
    require(manifest_root.find('.//{*}StartupTask').get('Enabled')=='false','startup must be opt-in')
    require(manifest_root.find('.//{*}FileTypeAssociation').get('Parameters')=='--install-plugin "%1"','file association')
    require(manifest_root.find('.//{*}FileType').text=='.snapling','file extension')
    require({e.get('Language') for e in manifest_root.findall('.//{*}Resource')}=={'zh-CN','en-US','ja-JP','ko-KR'},'locales')
    require([e.get('Name') for e in manifest_root.findall('.//{*}Capability')]==['runFullTrust'],'capabilities')
    with tempfile.TemporaryDirectory(prefix='snapling-sdk-',dir=app/'target') as work:
        cwd=Path(work)
        stage=cwd/'input'
        stage.mkdir()
        expected={}
        for k,src in payload.items():
            require(not src.is_symlink() and src.resolve().is_relative_to(app if k in files else msix),k)
            content=src.read_bytes()
            require(content and not any(x in content for x in [str(Path.home()).encode(),str(Path.home()).encode('utf-16-le')]),'Private path or empty file in '+k)
            if k.endswith('.exe'):
                pe=struct.unpack_from('<I',content,60)[0]
                require(content[pe:pe+6]==b'PE\0\0\x64\x86','x64 expected')
            dst=stage/k
            dst.parent.mkdir(parents=True,exist_ok=True)
            dst.write_bytes(content)
            expected[k]=digest(content)
        (stage/'AppxManifest.xml').write_bytes(xml)
        pack=cwd/'test-only.msix'
        subprocess.run([make,'pack','/d',stage,'/p',pack,'/o'],check=True)
        subprocess.run([make,'unpack','/p',pack,'/d',cwd/'out','/o'],check=True)
        with zipfile.ZipFile(pack) as z:
            require(z.testzip() is None,'CRC failure')
        tree=cwd/'out'
        names={p.relative_to(tree).as_posix() for p in tree.rglob('*') if p.is_file()}
        require(not names-set(expected)-{'AppxManifest.xml','AppxBlockMap.xml','[Content_Types].xml','AppxMetadata/CodeIntegrity.cat'},'unexpected file '+str(names-set(expected)))
        for k,h in expected.items():
            require(digest((tree/k).read_bytes())==h,k)
        ident=ET.parse(tree/'AppxManifest.xml').getroot().find('{*}Identity')
        require(all(ident.get(key)==identity[key] for key in ('Name','Publisher','Version')),'identity changed')
        subprocess.run(['node',app/'kernel/check-bundle.cjs',tree/'kernel'],check=True,cwd=app)
        report={'scope':'Unsigned x64 MSIX. SDK roundtrip and mock provider tests. No Store certification.',
                'sha256':digest(pack.read_bytes()),'manifestSHA256':digest(xml),
                'sdk':make.parents[1].name,'testIdentity':identity['Name']=='Snapling.Local.Preflight',
                'architecture':'x64','version':identity['Version'],'bytes':pack.stat().st_size,'payloadSHA256':expected}
        with output.open('xb') as dest:
            dest.write(pack.read_bytes())
        require(digest(output.read_bytes())==report['sha256'],'copy failed')
    output.with_suffix('.report.json').write_text(json.dumps(report,indent=2,ensure_ascii=False)+'\n',encoding='utf8')
    print('OK, SDK pack/unpack,',len(expected),'payload files verified, bytes',report['bytes'])
if __name__=='__main__': run()
