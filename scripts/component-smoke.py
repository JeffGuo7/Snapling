"""Verify installation with a fresh test key and an isolated real component window."""
import os
from pathlib import Path
import platform
import runpy
import shutil
import subprocess
import tempfile
import json
from cryptography.hazmat.primitives.asymmetric.ed25519 import Ed25519PrivateKey

root = Path(__file__).resolve().parents[1]
plugins = root.parent / 'Snapling-Plugins'
exe = plugins / 'components/voiceover/target/debug/snapling-voiceover'
if os.name == 'nt':
    exe = exe.with_suffix('.exe')
manifest = plugins / 'plugins/official/studio.voiceover/studio.voiceover.snapling'
meta = json.loads(manifest.read_text(encoding='utf8'))
system = {'Windows':'windows', 'Darwin':'macos', 'Linux':'linux'}[platform.system()]
arch = {'amd64':'x86_64','arm64':'aarch64'}.get(platform.machine().lower(), platform.machine().lower())
stem = f"{meta['id']}-{meta['version']}-{system}-{arch}"
key = Ed25519PrivateKey.generate()
sign = runpy.run_path(str(plugins / 'scripts/sign_component.py'))['sign']
with tempfile.TemporaryDirectory() as tmp:
    shutil.copy(manifest, tmp)
    shutil.copy(plugins / "catalog.json", tmp)
    (Path(tmp) / (stem+'.slc')).write_bytes(sign(key, stem, exe.read_bytes()))
    env = dict(os.environ, SNAPLING_COMPONENT_PUBLIC_KEY=key.public_key().public_bytes_raw().hex(),
               SNAPLING_COMPONENT_FIXTURE=tmp)
    subprocess.run(['cargo','test','--locked','--offline','--lib','signed_install','--','--ignored'], env=env, cwd=root, check=True)
