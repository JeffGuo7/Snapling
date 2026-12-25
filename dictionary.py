"""Build the optional two-letter bucket index. Python is only used for packaging."""
import csv, hashlib, pathlib, re, struct, urllib.request
root = pathlib.Path(__file__).resolve().parent
src = root / 'target/ecdict.csv'
src.parent.mkdir(exist_ok=True)
if not src.exists():
    urllib.request.urlretrieve('https://raw.githubusercontent.com/skywind3000/ECDICT/39cfb9672c0906b63569e0453c2e6abfb9ab182a/ecdict.csv',src)
if hashlib.sha256(src.read_bytes()).hexdigest() != 'd1ecbdf9ee2b920afb6f430ca6b6bb9f559588cf0dff86e04bd255f9390843cc':
    raise ValueError("ECDICT checksum mismatch")
words = {}
with src.open(encoding='utf-8') as f:
    for row in csv.DictReader(f):
        word = row['word']
        key = word.lower()
        if not re.fullmatch("[a-z][a-z'-]*",key) or (key in words and word!=key):
            continue
        defs = [v.strip() for v in row['translation'].split('\\n') if v.strip()]
        if defs:
            words[key] = '；'.join(defs[:4]).replace('\t',' ').replace('\n',' ').replace(', ','、')[:210]
words.update(dict(download='下载', downloads='下载内容', upload='上传', save='保存；节省；挽救', settings='设置；选项',
                  hello='你好；喂', cancel='取消；撤销', clipboard='剪贴板', screenshot='截图；屏幕快照', lightweight='轻量的；轻便的；轻量级',
                  select='选择；选中；精选的', selected='已选中；挑选出的', selection='选区；选择；选集', copy='复制；副本；抄写',
                  paste='粘贴；糊状物', enable='启用；使能够', disable='禁用；使失效', apply='应用；申请；适用', retry='重试',
                  open='打开；开放的；营业中', close='关闭；靠近；亲密的', translation='翻译；译文；平移', translate='翻译；转化',
                  file='文件；档案；归档；提交', folder='文件夹', browser='浏览器；浏览者', privacy='隐私；私密性',
                  search='搜索；查找；搜寻', share='分享；共享；份额', dashboard='仪表盘；控制面板', preferences='偏好设置；偏好',
                  default='默认值；默认的；违约', install='安装；设置', update='更新；最新消息', offline='离线的；未联网的'))
buckets = [bytearray() for _ in range(26*27)]
for k,v in sorted(words.items()):
    i=(ord(k[0])-97)*27+(ord(k[1])-96 if len(k)>1 and k[1].isalpha() else 0)
    buckets[i].extend((k+'\t'+v+'\n').encode())
offset = 4*(len(buckets)+1)
with (root/'portable/models/words.bin').open('wb') as f:
    for data in buckets+[b'']:
        f.write(struct.pack('<I',offset))
        offset+=len(data)
    for data in buckets:
        f.write(data)
print(len(words), 'entries')
