"""Independent primitive state-rule semantics; no runtime/verification claim."""
import copy
import hashlib
import json
from pathlib import Path
from jsonschema import Draft202012Validator

root = Path(__file__).resolve().parents[2] / 'docs/v2'
canonical = lambda v: json.dumps(v, sort_keys=True, separators=(',', ':'), ensure_ascii=False).encode()
source = json.loads((root / 'project-source.fixture.json').read_bytes())
types = {t['id']:t for t in source['modules']['types']['body']['types']}
fields = source['modules']['state']['body']['state']['fields']

def scalar(value, spec):
    kind = spec['kind']
    assert kind in ('bool', 'bounded_u64')
    if kind == 'bool':
        assert type(value) is bool
    else:
        assert type(value) is int and 0 <= value <= spec['max']

def operand(term, state):
    kind = term['kind']
    if kind == 'state':
        assert set(term) == {'kind','field'}
        name = term['field']
        scalar(state[name], types[fields[name]])
        return state[name]
    assert kind in ('bool','u64') and set(term) == {'kind','value'}
    value = term['value']
    assert (kind == 'bool' and type(value) is bool) or (kind == 'u64' and type(value) is int and 0 <= value <= 9007199254740991)
    return value

def predicate(expr, state):
    kind = expr['kind']
    if kind == 'bool':
        return operand(expr,state)
    if kind == 'not':
        assert set(expr) == {'kind','value'}
        return not predicate(expr['value'],state)
    if kind in ('all','any'):
        assert set(expr) == {'kind','values'} and 1 <= len(expr['values']) <= 16
        values = [predicate(p,state) for p in expr['values']] # Validate even short-circuited branches.
        return all(values) if kind == 'all' else any(values)
    if kind == 'is_true':
        assert set(expr) == {'kind','value'}
        value = operand(expr['value'],state)
        assert type(value) is bool
        return value
    assert kind in ('eq','lt','lte') and set(expr) == {'kind','left','right'}
    left,right = operand(expr['left'],state),operand(expr['right'],state)
    assert type(left) is type(right)
    if kind == 'eq':
        return left == right
    assert type(left) is int
    return left < right if kind == 'lt' else left <= right

cases = json.loads((root / 'state-rule-evaluation.cases.json').read_bytes())
for case in cases:
    try:
        state = case['state']
        assert set(state) == set(fields)
        for field in fields:
            scalar(state[field],types[fields[field]])
        actual = predicate(case['predicate'],state)
    except Exception:
        actual = 'ERROR'
    assert actual == case['expected'], case['id']

schema = json.loads((root / 'state-rule-evaluation.schema.json').read_bytes())
Draft202012Validator.check_schema(schema)
validator = Draft202012Validator(schema)
fixture = json.loads((root / 'state-rule-evaluation.fixture.json').read_bytes())
validator.validate(fixture)
assert fixture['state_sha256'] == hashlib.sha256(canonical(source['modules']['state']['body']['state']['initial'])).hexdigest()
for key, value in [('schema_version',2),('proof_level','VERIFIED'),('complete',False),('state_sha256','main')]:
    changed = copy.deepcopy(fixture)
    changed[key] = value
    assert list(validator.iter_errors(changed)),key
changed = copy.deepcopy(fixture)
changed['raw_state'] = {}
assert list(validator.iter_errors(changed))
print(json.dumps(dict(status='PASS',cases=len(cases),positive=1,negative_schema=5)))
