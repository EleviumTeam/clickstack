"""Pre-implementation composite source shape, pins and identity reference."""
import copy
import hashlib
import json
from pathlib import Path
from jsonschema import Draft202012Validator
from referencing import Registry, Resource

root = Path(__file__).resolve().parents[2] / "docs/v2"
canonical = lambda v: json.dumps(v, sort_keys=True, separators=(',', ':'), ensure_ascii=False).encode()
digest = lambda b: hashlib.sha256(b).hexdigest()
schema = json.loads((root / 'project-source.schema.json').read_bytes())
knowledge = json.loads((root / 'knowledge-contract.schema.json').read_bytes())
registry = Registry().with_resource('https://clickstack.dev/contracts/knowledge-contract.schema.json', Resource.from_contents(knowledge))
validator = Draft202012Validator(schema, registry=registry)
Draft202012Validator.check_schema(schema)
raw = (root / 'project-source.fixture.json').read_bytes()
good = json.loads(raw)
validator.validate(good)
assert canonical(good) == raw

def reference(value):
    validator.validate(value)
    manifest = value['manifest']
    assert len(canonical(manifest)) + 1 <= 262144
    assert manifest['project_id'] == value['knowledge']['project_id']
    assert manifest['knowledge']['sha256'] == digest(canonical(value['knowledge']))
    paths = ['modules.project.json', manifest['knowledge']['path']]
    assert len(manifest['modules']) == len(value['modules'])
    for pin in manifest['modules']:
        paths.append(pin['path'])
        assert pin['sha256'] == digest(canonical(value['modules'][pin['name']]) + b'\n')
    folded = sorted(p.lower() for p in paths)
    assert len(folded) == len(set(folded))
    files = set(folded)
    assert not any('/'.join(p.split('/')[:i]) in files for p in folded for i in range(1, len(p.split('/'))))
    normalized = copy.deepcopy(manifest)
    del normalized['project_id'], normalized['knowledge']
    normalized['schema_version'] = 1
    return dict(project_root=digest(canonical(value)), knowledge_revision=digest(canonical(value['knowledge'])), module_source_root=digest(canonical(dict(domain='clickstack.module-root', schema_version=1, manifest_sha256=digest(canonical(normalized)+b'\n'), modules=normalized['modules']))))

assert reference(good) == json.loads((root / 'project-source.roots.json').read_bytes())
negative = 0
def refuse(value):
    global negative
    try:
        reference(value)
    except Exception:
        negative += 1
        return
    raise AssertionError('invalid fixture admitted')

for path in ['', '/absolute', '../k.json', 'a//k.json', 'a/./k', 'a/../k', '.git/k', 'a/.clickstack/k', '.GIT/config', 'a/.ClickStack/k', 'a\\k', 'MODULES.PROJECT.JSON', 'modules', 'MODULES/ENTRY.JSON', 'modules/entry.json/subfile', 'x' * 262144]:
    changed = copy.deepcopy(good)
    changed['manifest']['knowledge']['path'] = path
    refuse(changed)
changed = copy.deepcopy(good)
overhead = len(canonical(changed['manifest'])) + 1 - len(changed['manifest']['knowledge']['path'])
changed['manifest']['knowledge']['path'] = 'x' * (262144 - overhead)
reference(changed)
changed['manifest']['knowledge']['path'] += 'x'
refuse(changed)
for target, key in [((), 'knowledge'), (('manifest',), 'project_id'), (('manifest','knowledge'), 'sha256')]:
    changed = copy.deepcopy(good)
    obj = changed
    for name in target:
        obj = obj[name]
    del obj[key]
    refuse(changed)
for mutate in [
    lambda v: v.update(schema_version=1),
    lambda v: v.update(approved=True),
    lambda v: v['manifest'].update(schema_version=1),
    lambda v: v['manifest'].update(project_id='other'),
    lambda v: v['knowledge']['decisions'][0].update(reason='Tampered'),
    lambda v: v['manifest']['knowledge'].update(path='modules.project.json'),
    lambda v: v['manifest']['knowledge'].update(path=v['manifest']['modules'][0]['path']),
]:
    changed = copy.deepcopy(good)
    mutate(changed)
    refuse(changed)
print(json.dumps(dict(status='PASS', positive=1, negative=negative)))
