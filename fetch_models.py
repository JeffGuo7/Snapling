import hashlib, json, pathlib, concurrent.futures, requests, time
base=pathlib.Path(__file__).parent/'portable'/'models'
def fetch(job):
    repo,rev,item=job
    name=item['rfilename']
    dst=base/repo/name.split('/')[-1]
    dst.parent.mkdir(exist_ok=True,parents=True)
    for attempt in range(4):
        host=['huggingface.co','hf-mirror.com'][attempt%2]
        try:
            if dst.exists() and not attempt: data=dst.read_bytes()
            else:
                url=f'https://{host}/Xenova/opus-mt-{repo}/resolve/{rev}/{name}?download=true'
                if attempt>=2: url+='&v='+str(int(time.time()))
                r=requests.get(url,timeout=(12,90))
                if not r.ok: raise ValueError(r.status_code)
                data=r.content
            if 'lfs' in item: ok=hashlib.sha256(data).hexdigest()==item['lfs']['sha256']
            else: ok=hashlib.sha1(f'blob {len(data)}\0'.encode()+data).hexdigest()==item['blobId']
            if not ok: raise ValueError(f'bad file {len(data)}')
            dst.write_bytes(data)
            print('verified',repo,name,len(data),flush=True)
            return
        except Exception as e: print(repo,name,host,str(e)[:110],flush=True)
    raise RuntimeError(name)
jobs=[]
for repo,rev in [('en-zh','046f55aec303cdee3e0318604406d4df20f1e8ea'),('zh-en','39d480d52a9ea3065a1f117adfe4dbc55de10e6f')]:
    m=requests.get(f'https://huggingface.co/api/models/Xenova/opus-mt-{repo}/revision/{rev}?blobs=true',timeout=15).json()
    for item in m['siblings']:
        if item['rfilename'] in ('onnx/encoder_model_quantized.onnx','onnx/decoder_model_merged_quantized.onnx','source.spm','vocab.json','config.json','README.md'):
            jobs.append((repo,rev,item))
if len(jobs)!=12: raise RuntimeError('Missing files')
with concurrent.futures.ThreadPoolExecutor(6) as pool: list(pool.map(fetch,jobs))
