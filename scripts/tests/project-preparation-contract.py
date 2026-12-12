"""Synthetic wire fixture: consistency checks, never kernel/approval authority."""
import copy
import hashlib
import json
from pathlib import Path
from jsonschema import Draft202012Validator
from referencing import Registry, Resource

root = Path(__file__).resolve().parents[2] / 'docs/v2'
canonical = lambda v: json.dumps(v, sort_keys=True, separators=(',', ':'), ensure_ascii=False).encode()
digest = lambda v: hashlib.sha256(canonical(v)).hexdigest()
schema = json.loads((root / 'project-preparation.schema.json').read_bytes())
knowledge = json.loads((root / 'knowledge-contract.schema.json').read_bytes())
registry = Registry().with_resource('https://clickstack.dev/contracts/knowledge-contract.schema.json', Resource.from_contents(knowledge))
validator = Draft202012Validator(schema, registry=registry)
Draft202012Validator.check_schema(schema)
good = json.loads((root / 'project-preparation.fixture.json').read_bytes())

def reference(value):
    validator.validate(value)
    context, template = value['context'], value['proposal_template']
    module, knowledge = context['module_context'], context['knowledge_context']
    assert len(canonical(context)) <= 524288
    assert len(canonical(template)) <= 294912
    assert len(canonical(module)) <= 262144
    assert len(canonical(knowledge)) <= 262144
    assert template['preparation_id'] == digest(context)
    assert template['project_root'] == context['project_root']
    assert template['knowledge_revision'] == context['knowledge_revision'] == knowledge['knowledge_revision']
    assert module['source_root'] == knowledge['source_root']
    assert context['profile_sha256'] == module['profile_sha256']
    assert template['plan']['base_root'] == module['base_root']
    assert template['plan']['context_id'] == digest(module)
    assert template['intent']['targets'] == module['targets']
    expected = {(t['section'], t['id']):t['sha256'] for t in module['declaration_hashes']}
    actual = {(o['section'], o['id']):o['expected_declaration_sha256'] for o in template['plan']['operations']}
    assert len(actual) == len(template['plan']['operations'])
    assert actual == expected

reference(good)
cases = [
    (['context', 'schema_version'], 1),
    (['context', 'proof_level'], 'VERIFIED'),
    (['context', 'knowledge_context', 'complete'], False),
    (['context', 'knowledge_context', 'source_root'], 'f' * 64),
    (['context', 'knowledge_context', 'knowledge_revision'], 'f' * 64),
    (['context', 'module_context', 'profile_sha256'], 'f' * 64),
    (['context', 'task_sha256'], 'f' * 64),
    (['context', 'toolchain_sha256'], 'f' * 64),
    (['proposal_template', 'schema_version'], 1),
    (['proposal_template', 'project_root'], 'f' * 64),
    (['proposal_template', 'knowledge_revision'], 'f' * 64),
    (['proposal_template', 'preparation_id'], 'f' * 64),
    (['proposal_template', 'intent', 'targets'], []),
    (['proposal_template', 'plan', 'base_root'], 'f' * 64),
    (['proposal_template', 'plan', 'context_id'], 'f' * 64),
    (['proposal_template', 'plan', 'operations', 0, 'expected_declaration_sha256'], 'f' * 64),
]
for keys, replacement in cases:
    value = copy.deepcopy(good)
    target = value
    for key in keys[:-1]:
        target = target[key]
    target[keys[-1]] = replacement
    try:
        reference(value)
    except Exception:
        continue
    raise AssertionError(keys)
for key in ['project_root', 'knowledge_revision', 'module_context', 'knowledge_context']:
    value = copy.deepcopy(good)
    del value['context'][key]
    assert list(validator.iter_errors(value)), key
value = copy.deepcopy(good)
value['proposal_template']['knowledge_override'] = {}
assert list(validator.iter_errors(value))
print(json.dumps(dict(status='PASS', positive=1, negative=len(cases)+5)))
