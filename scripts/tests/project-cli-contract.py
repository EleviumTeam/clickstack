"""Synthetic v2 admission/run wire consistency; not filesystem/Git authority."""
import copy
import hashlib
import json
from pathlib import Path
from jsonschema import Draft202012Validator
from referencing import Registry, Resource

root = Path(__file__).resolve().parents[2] / 'docs/v2'
canonical = lambda v: json.dumps(v, sort_keys=True, separators=(',', ':'), ensure_ascii=False).encode()
digest = lambda b: hashlib.sha256(b).hexdigest()
registry = Registry()
for name in ['knowledge-contract', 'project-source']:
    schema = json.loads((root / (name + '.schema.json')).read_bytes())
    registry = registry.with_resource('https://clickstack.dev/contracts/' + name + '.schema.json', Resource.from_contents(schema))
schema = json.loads((root / 'project-cli.schema.json').read_bytes())
Draft202012Validator.check_schema(schema)
validator = Draft202012Validator(schema, registry=registry)
raw = (root / 'project-cli.fixture.json').read_bytes()
good = json.loads(raw)
assert canonical(good) == raw
prepared = json.loads((root / 'project-preparation.fixture.json').read_bytes())

def reference(value):
    validator.validate(value)
    admission, run = value['admission'], value['run']
    assert len(canonical(admission)) <= 5 * 1024 * 1024
    source = admission['source']
    assert run['admission_sha256'] == digest(canonical(admission))
    assert run['project_id'] == admission['project_id'] == source['manifest']['project_id'] == source['knowledge']['project_id']
    assert run['project_root'] == digest(canonical(source))
    assert run['knowledge_revision'] == digest(canonical(source['knowledge']))
    assert run['preparation_id'] == prepared['proposal_template']['preparation_id']
    assert run['project_root'] == prepared['context']['project_root']
    expected = {'modules.project.json': digest(canonical(source['manifest']) + b'\n')}
    expected.update({p['path']: p['sha256'] for p in source['manifest']['modules']})
    expected[source['manifest']['knowledge']['path']] = source['manifest']['knowledge']['sha256']
    actual = {f['path']: f['sha256'] for f in run['source_files']}
    assert len(actual) == len(run['source_files'])
    assert actual == expected
    assert len({tuple(f['file_id']) for f in run['source_files']}) == len(run['source_files'])

reference(good)
negative = 0
def refuse(value):
    global negative
    try:
        reference(value)
    except Exception:
        negative += 1
        return
    raise AssertionError('invalid fixture admitted')

cases = [
    (['admission', 'schema_version'], 1),
    (['admission', 'authority'], 'MODEL_APPROVED'),
    (['admission', 'release_authorized'], True),
    (['admission', 'source', 'manifest', 'schema_version'], 3),
    (['admission', 'project_id'], 'other'),
    (['run', 'project_id'], 'other'),
    (['run', 'admission_sha256'], 'f' * 64),
    (['run', 'preparation_id'], 'f' * 64),
    (['run', 'project_root'], 'f' * 64),
    (['run', 'knowledge_revision'], 'f' * 64),
    (['run', 'host', 'path'], '../binary'),
    (['run', 'status'], 'APPLIED'),
    (['run', 'source_files', 0, 'sha256'], 'f' * 64),
    (['run', 'source_files', 0, 'file_id'], good['run']['source_files'][1]['file_id']),
]
for keys, replacement in cases:
    value = copy.deepcopy(good)
    target = value
    for key in keys[:-1]:
        target = target[key]
    target[keys[-1]] = replacement
    refuse(value)
for family, key in [('admission', 'source'), ('admission', 'toolchain'), ('run', 'root_id'), ('run', 'preparation_id')]:
    value = copy.deepcopy(good)
    del value[family][key]
    refuse(value)
value = copy.deepcopy(good)
value['run']['source_files'].pop()
refuse(value)
value = copy.deepcopy(good)
value['admission']['repository'] = '/example/unopened'
refuse(value)
print(json.dumps(dict(status='PASS', positive=1, negative=negative)))
